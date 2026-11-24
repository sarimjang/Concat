# M5 parent integration — pending independent review

完整讀A/B/C，採共同的worker-no-document-write、restricted broker、private immutable drafts、separate integration、unknown liabilities與honest benchmark。

Parent補足/選擇：
- logicalTaskId與M0 authorityTaskId分開；每attempt/enrollment有獨立task授權身份，operationId不重用成taskId。原principal/authorized lead最小outcome-read沿M0，不用actor label impersonation。
- DAG有worker-author、host-publish、host-integrate三種node。Intermediate definitions若需供CompoundCall使用，必經有授權的host-publish gate；不假設private draft digest自動跨workspace可解析。Worker不publish，未授權gate停住。
- Choose broker-owned model/tool loop；local deterministic workers只驗execution plumbing。不可把arbitrary CLI/native tools說成prompt sandbox。
- Retry只在前attempt已fenced且effect/work已對帳後建立新attempt；未知request/費用不因timeout/restart釋放，M5 accounting跨runs保留liability。
- Accepted outputs固定；替換accepted結果/改DAG要新run。底層op重送保持identity，重新prepare必新opId/已授權語意，不放寬global CAS。
- Run cancellation固定run或task+descendants，逐authority ack；pending grant enrollment也要等對帳，notFound不等同未來不會出grant。
- 無預設provider/egress授權、無硬現金上限宣稱；與等品質serial-DAG baseline量測，monolithic single-agent比較另列，禁止造speedup。

M0/M1/M2/M3不改語意；若真接口缺少必要authenticated issuance/outcome-read，apply前回owner，不把planning引用當已實作。
