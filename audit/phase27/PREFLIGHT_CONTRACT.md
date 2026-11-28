# Preflight Contract

Order: `VERIFY → PREFLIGHT → CLAIM → EXECUTE → COMMIT`.

`preflight_resume_authorization` performs every binding, certificate, protected
schedule, replay, resource and horizon check with `consume_authorization=false`.
No ledger file, clock advance, asset/inventory mutation or committed event is
produced on rejection.

The durable wrapper runs preflight first. Only a successful preflight may call
`claim_id`. A rejected request leaves the ledger directory untouched.
