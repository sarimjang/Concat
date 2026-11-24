"""Read-only regression coverage for Rust cfg(test) inventory filtering.

Run: python3 -B -m unittest discover -s scripts/tests -v
No locale writes, app startup, or Rust build is involved.
"""
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch
from contextlib import redirect_stdout
import io


SCRIPT = Path(__file__).resolve().parents[1] / "locales.py"
SPEC = importlib.util.spec_from_file_location("concat_locales", SCRIPT)
locales = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(locales)


def keys(source):
    return {
        locales.unescape(match.group(1))
        for match in locales.RUST_CALL.finditer(locales.live(source, True))
    }


class RustTestItemFilteringTests(unittest.TestCase):
    def test_real_format_production_after_midfile_test_module(self):
        source = (locales.CRATE / "src" / "format.rs").read_text(encoding="utf-8")
        expected = {
            "format.almostDone", "format.sLeft", "format.minutesSecondsLeft",
            "format.seconds", "format.minutes", "format.hoursMinutes",
        }
        self.assertTrue(expected <= keys(source), expected - keys(source))

    def test_midfile_module_excludes_fake_keys_but_keeps_following_code(self):
        source = '''
fn before() { t("fixture.before"); }
#[cfg(test)]
mod tests {
    fn nested() { if true { t("fake.nested"); } }
}
fn after() { tf("fixture.after", &[]); }
'''
        self.assertEqual(keys(source), {"fixture.before", "fixture.after"})

    def test_test_only_fake_key_is_excluded_even_at_end_of_file(self):
        self.assertEqual(keys('''
fn production() { t("fixture.production"); }
#[cfg(test)]
mod tests { fn example() { t("fake.only"); } }
'''), {"fixture.production"})

    def test_lexical_delimiters_inside_test_item_do_not_end_it(self):
        # Unbalanced braces, nested comments, escaped quotes, chars and
        # lifetimes must not confuse the boundary of the enclosing item.
        source = r'''
fn before() { t("fixture.before"); }
#[cfg(test)]
mod tests {
    const NORMAL: &str = "} \\\" { #[cfg(test)]";
    const RAW: &str = r###"} "## { #[cfg(test)]"###;
    const RAW_BYTES: &[u8] = br##"} {"##;
    /* } /* { nested */ } */
    // } not the end of the module
    fn sample<'a>(value: &'a str) -> &'a str {
        let chars = ('}', '{', '\'', '\\', b'}');
        'again: loop { if true { break 'again; } }
        t("fake.deep");
        value
    }
    fn last() { t("fake.last"); }
}
fn after() { t("fixture.after"); }
'''
        self.assertEqual(keys(source), {"fixture.before", "fixture.after"})

    def test_attribute_text_in_production_literals_or_comments_is_not_a_gate(self):
        fixtures = {
            "string": r'const EXAMPLE: &str = "escaped \\"; const MARK: &str = "#[cfg(test)]";',
            "raw_string": 'const EXAMPLE: &str = r##"#[cfg(test)] } {"##;',
            "line_comment": '// #[cfg(test)] mod not_an_item {',
            "block_comment": '/* #[cfg(test)] /* nested */ } */',
        }
        for name, prefix in fixtures.items():
            with self.subTest(name=name):
                self.assertEqual(keys(prefix + '\nfn after() { t("fixture.after"); }'),
                                 {"fixture.after"})

    def test_multiple_gated_items_leave_intervening_and_trailing_production(self):
        source = '''
#[cfg(test)]
fn helper() { t("fake.helper"); }
fn middle() { t("fixture.middle"); }
#[cfg(test)]
#[allow(dead_code)]
mod tests { fn sample() { t("fake.sample"); } }
fn after() { t("fixture.after"); }
'''
        self.assertEqual(keys(source), {"fixture.middle", "fixture.after"})

    def test_semicolon_terminated_test_item_does_not_consume_next_function(self):
        source = '''
#[cfg(test)]
const EXAMPLE: &str = "test fixture } {";
fn after() { t("fixture.after"); }
'''
        self.assertEqual(keys(source), {"fixture.after"})

    def test_const_expression_continues_after_inner_block_until_semicolon(self):
        source = '''
#[cfg(test)]
const EXAMPLE: (&str, &str) = ({ "inner }" }, t("fake.constTail"));
fn after() { t("fixture.after"); }
'''
        self.assertEqual(keys(source), {"fixture.after"})

    def test_external_module_with_path_attribute_and_visible_helper(self):
        source = '''
#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
fn middle() { t("fixture.middle"); }
#[cfg(test)]
pub(crate) fn helper<'a>(value: &'a str) -> &'a str {
    t("fake.helper");
    value
}
fn after() { t("fixture.after"); }
'''
        self.assertEqual(keys(source), {"fixture.middle", "fixture.after"})

    def test_slint_path_is_unchanged(self):
        source = '// I18n.t("fake.comment")\nI18n.t("fixture.before")\n#[cfg(test)]\nI18n.t("fixture.after")'
        result = locales.live(source, False)
        self.assertEqual({m.group(1) for m in locales.SLINT_CALL.finditer(result)},
                         {"fixture.before", "fixture.after"})


class IndirectInventoryTests(unittest.TestCase):
    PRODUCER = '''fn dismissed_notice() {
        Some("settings.updateWaitsForQuit");
        Some("settings.updateWaitsForRestart");
    }'''
    CONSUMER = '''fn confirm_dismissed() {
        if let Some(key) = self.confirm.take().as_ref().and_then(dismissed_notice) {
            self.notify(&t(key), false);
        }
    }'''

    def scan(self, producer, consumer=None):
        consumer = self.CONSUMER if consumer is None else consumer
        def source(path, **kwargs):
            return producer if path.name == 'studio.rs' else consumer
        with patch.object(Path, 'read_text', source):
            return locales.indirect_keys()

    def test_both_explicit_keys_registered(self):
        self.assertEqual(self.scan(self.PRODUCER), (locales.INDIRECT_KEYS, []))

    def test_missing_or_test_only_producer_is_visible_error(self):
        for producer in ['', '#[cfg(test)] mod tests {' + self.PRODUCER + '}',
                         '/* ' + self.PRODUCER + ' */',
                         'const TEXT: &str = r###"' + self.PRODUCER + '"###;']:
            with self.subTest(producer=producer):
                found, problems = self.scan(producer)
                self.assertEqual(found, set())
                self.assertEqual(len(problems), 2)
                self.assertTrue(all('producer' in problem for problem in problems))

    def test_missing_or_test_only_consumer_is_visible_error(self):
        for consumer in ['', '#[cfg(test)] ' + self.CONSUMER,
                         self.CONSUMER.replace('t(key)', 'other(key)')]:
            with self.subTest(consumer=consumer):
                found, problems = self.scan(self.PRODUCER, consumer)
                self.assertEqual(found, set())
                self.assertTrue(all('consumer' in problem for problem in problems))

    def test_inventory_includes_registered_keys_and_surfaces_stale_errors(self):
        english = {key: key for key in locales.INDIRECT_KEYS}
        with patch.object(locales, 'read', return_value=english), \
             patch.object(locales, 'code_keys', return_value=set()), \
             patch.object(locales, 'indirect_keys', return_value=(locales.INDIRECT_KEYS, [])):
            self.assertEqual(locales.inventory(), (english, []))
        with patch.object(locales, 'read', return_value=english), \
             patch.object(locales, 'code_keys', return_value=set()), \
             patch.object(locales, 'indirect_keys', return_value=(set(), ['stale registration'])):
            self.assertEqual(locales.inventory(), ({}, ['stale registration']))

    def test_preflight_problem_returns_before_any_write(self):
        # Invoke only with mocked inventory and a forbidden-write sentinel;
        # never execute the write-mode CLI or touch any locale files.
        for problem in ['stale indirect key registration', 'no English', 'not a key']:
            with self.subTest(problem=problem), \
                 patch.object(locales, 'inventory', return_value=({}, [problem])), \
                 patch.object(locales.sys, 'argv', ['locales.py']), \
                 patch.object(locales, 'write', side_effect=AssertionError('write forbidden')) as writer, \
                 redirect_stdout(io.StringIO()) as output:
                self.assertEqual(locales.main(), 1)
                writer.assert_not_called()
                self.assertIn(problem, output.getvalue())


if __name__ == "__main__":
    unittest.main()
