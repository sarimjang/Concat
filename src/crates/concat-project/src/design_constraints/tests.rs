use super::*;
use crate::editing_strategies::Guide;

const OPTIONS: [Item<'static>; 3] = [
    Item {
        label: "Allow once",
        width: 200,
        height: 48,
    },
    Item {
        label: "Always allow",
        width: 240,
        height: 48,
    },
    Item {
        label: "Deny",
        width: 80,
        height: 48,
    },
];

fn layout(width: u32, height: u32) -> Layout {
    Layout {
        size: Size { width, height },
        safe: Rect {
            x0: 0,
            y0: 0,
            x1: width,
            y1: height,
        },
        minimum_text_height: 48,
    }
}

fn scene() -> Scene<'static> {
    Scene {
        title: Some(Item {
            label: "Title",
            width: 600,
            height: 48,
        }),
        consent: &[],
        mask: None,
        palette: Palette::Cool,
        motion: Guide::Static,
        focus: None,
        cut: Some(TimeSpan { start: 1., end: 2. }),
        caption: Some("the caption"),
        interval: Some(TimeSpan {
            start: 10.,
            end: 20.,
        }),
    }
}

fn title_of(constraints: &Constraints<'_>) -> Placement {
    *constraints
        .placements
        .iter()
        .find(|placement| placement.role == "title")
        .expect("a title placement")
}

// spectra-scenario: design-constraints / A landscape design on a tall frame
// spectra-scenario: design-constraints / A landscape design on a tall frame / Four sizes, four answers
#[test]
fn four_sizes_have_their_own_conditions() {
    // spectra-scenario: design-constraints / Each declared size gets its own conditions
    // spectra-scenario: design-constraints / Each declared size gets its own conditions / Four sizes, four answers
    let layouts = [
        layout(1920, 1080),
        layout(1080, 1920),
        layout(720, 1280),
        layout(1080, 1080),
    ];
    let made = constrain(&scene(), &layouts, Owners::native()).expect("conditions");
    assert_eq!(made.len(), 4);
    for (constraints, layout) in made.iter().zip(&layouts) {
        assert_eq!(constraints.size, layout.size);
        assert!(
            title_of(constraints).rect.height() >= layout.minimum_text_height,
            "every text height is at least the declared minimum"
        );
    }
    for i in 0..made.len() {
        for j in i + 1..made.len() {
            assert_ne!(
                title_of(&made[i]).rect,
                title_of(&made[j]).rect,
                "each size has its own placement"
            );
        }
    }
}

#[test]
fn a_tall_frame_is_not_the_landscape_answer() {
    // spectra-scenario: design-constraints / Each declared size gets its own conditions
    let tall = constrain(&scene(), &[layout(1080, 1920)], Owners::native())
        .expect("conditions")
        .remove(0);
    assert_eq!(
        tall.size,
        Size {
            width: 1080,
            height: 1920
        }
    );
    assert_eq!(
        title_of(&tall).rect.height(),
        48,
        "the minimum is not scaled down with the frame"
    );
}

// spectra-scenario: design-constraints / No room for a consent option
#[test]
fn consent_options_that_do_not_fit_are_refused() {
    // spectra-scenario: design-constraints / Essential information is never shrunk or cropped
    let tight = Layout {
        safe: Rect {
            x0: 0,
            y0: 0,
            x1: 640,
            y1: 100,
        },
        ..layout(640, 360)
    };
    let scene = Scene {
        title: None,
        consent: &OPTIONS,
        ..scene()
    };
    assert_eq!(
        constrain(&scene, &[tight], Owners::native()),
        Err(Refusal::NoRoom {
            what: Essential::Consent
        }),
        "no option is dropped or shrunk"
    );
}

// spectra-scenario: design-constraints / Warmer colour leaves the cut alone
#[test]
fn warmer_colour_leaves_the_cut_and_caption_alone() {
    // spectra-scenario: design-constraints / Conflicts are explicit and only affected conditions change
    let layouts = [layout(1920, 1080)];
    let cool = constrain(&scene(), &layouts, Owners::native()).expect("cool");
    let warm = constrain(
        &Scene {
            palette: Palette::Warm,
            ..scene()
        },
        &layouts,
        Owners::native(),
    )
    .expect("warm");
    assert_ne!(cool[0].palette, warm[0].palette);
    assert_eq!(cool[0].placements, warm[0].placements);
    assert_eq!(cool[0].cut, warm[0].cut);
    assert_eq!(cool[0].caption, warm[0].caption);
    assert_eq!(cool[0].interval, warm[0].interval);
}

// spectra-scenario: design-constraints / A missing capability is reported
#[test]
fn a_missing_capability_is_reported() {
    // spectra-scenario: design-constraints / Only existing owners are bound
    let owners = Owners {
        typography: false,
        ..Owners::native()
    };
    assert_eq!(
        constrain(&scene(), &[layout(1920, 1080)], owners),
        Err(Refusal::NeedsCapability(Capability::Typography))
    );
}

#[test]
fn every_conflict_is_listed() {
    // spectra-scenario: design-constraints / Conflicts are explicit and only affected conditions change
    let scene = Scene {
        mask: Some(Rect {
            x0: 0,
            y0: 980,
            x1: 100,
            y1: 1060,
        }),
        focus: Some(Rect {
            x0: 0,
            y0: 1020,
            x1: 50,
            y1: 1040,
        }),
        ..scene()
    };
    let made = constrain(&scene, &[layout(1920, 1080)], Owners::native()).expect("conditions");
    let conflicts = &made[0].conflicts;
    assert!(conflicts.contains(&Conflict::Overlap {
        a: "title",
        b: "privacy mask"
    }));
    assert!(conflicts.contains(&Conflict::Overlap {
        a: "title",
        b: "focus"
    }));
    assert!(conflicts.contains(&Conflict::Overlap {
        a: "privacy mask",
        b: "focus"
    }));
}

// spectra-scenario: design-constraints / A changed size is recomputed
#[test]
fn a_changed_size_is_recomputed() {
    // spectra-scenario: design-constraints / The same input gives the same constraints
    let tall = constrain(&scene(), &[layout(1080, 1920)], Owners::native());
    let square = constrain(&scene(), &[layout(1080, 1080)], Owners::native());
    assert_ne!(tall, square, "the earlier answer is not returned");
    assert_eq!(
        constrain(&scene(), &[layout(1080, 1920)], Owners::native()),
        tall,
        "the same input is equal"
    );
}

#[test]
fn consent_keeps_its_own_heights_inside_the_safe_area() {
    // spectra-scenario: design-constraints / Essential information is never shrunk or cropped
    let options = [
        Item {
            label: "Allow once",
            width: 200,
            height: 96,
        },
        Item {
            label: "Always allow",
            width: 240,
            height: 48,
        },
        Item {
            label: "Deny",
            width: 80,
            height: 48,
        },
    ];
    let tight = Layout {
        safe: Rect {
            x0: 0,
            y0: 0,
            x1: 640,
            y1: 200,
        },
        ..layout(640, 360)
    };
    let stack = Scene {
        title: None,
        consent: &options,
        ..scene()
    };
    // The three options at their own heights need 192 of 200: they fit.
    let made = constrain(&stack, &[tight], Owners::native()).expect("the stack fits");
    for placement in &made[0].placements {
        assert!(placement.rect.inside(tight.safe), "{placement:?}");
    }
    assert!(
        !made[0]
            .conflicts
            .iter()
            .any(|conflict| matches!(conflict, Conflict::OutsideSafe { .. }))
    );

    // With no room at all, it refuses and names the options.
    let tall = [
        Item {
            height: 96,
            ..options[0]
        },
        Item {
            height: 96,
            ..options[1]
        },
        Item {
            height: 96,
            ..options[2]
        },
    ];
    let too_tall = Scene {
        title: None,
        consent: &tall,
        ..scene()
    };
    assert_eq!(
        constrain(&too_tall, &[tight], Owners::native()),
        Err(Refusal::NoRoom {
            what: Essential::Consent
        })
    );
}

#[test]
fn every_essential_role_is_refused_when_it_has_no_room() {
    // spectra-scenario: design-constraints / Essential information is never shrunk or cropped
    let narrow = Layout {
        safe: Rect {
            x0: 0,
            y0: 0,
            x1: 100,
            y1: 360,
        },
        ..layout(640, 360)
    };
    assert_eq!(
        constrain(&scene(), &[narrow], Owners::native()),
        Err(Refusal::NoRoom {
            what: Essential::Title
        })
    );
    let masked = Scene {
        mask: Some(Rect {
            x0: 500,
            y0: 0,
            x1: 600,
            y1: 100,
        }),
        ..scene()
    };
    let narrow_wide = Layout {
        safe: Rect {
            x0: 0,
            y0: 0,
            x1: 640,
            y1: 50,
        },
        ..layout(640, 360)
    };
    assert_eq!(
        constrain(&masked, &[narrow_wide], Owners::native()),
        Err(Refusal::NoRoom {
            what: Essential::PrivacyMask
        })
    );
}
