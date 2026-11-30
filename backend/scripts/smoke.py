#!/usr/bin/env python3
"""End-to-end smoke test of the running API (spec §7 voice flows + §9 acceptance).
Usage: python3 scripts/smoke.py [base_url]   (default http://localhost:4000)"""
import json, sys, time, urllib.request

BASE = (sys.argv[1] if len(sys.argv) > 1 else "http://localhost:4000") + "/api"
KEY = int(time.time() * 1000)

def call(method, path, body=None):
    req = urllib.request.Request(BASE + path, method=method, headers={"Content-Type": "application/json"},
                                 data=json.dumps(body).encode() if body is not None else None)
    with urllib.request.urlopen(req) as r:
        raw = r.read().decode()
        return json.loads(raw) if r.headers.get_content_type() == "application/json" else raw

def key():
    global KEY
    KEY += 1
    return f"smoke-{KEY}"

def check(label, cond, detail=""):
    print(("PASS " if cond else "FAIL ") + label + (f"  — {detail}" if detail else ""))
    return bool(cond)

ok = True
call("POST", "/admin/reset")

# 1. UPI payment → describe → confirm → bill
pay = call("POST", "/payments/simulate", {"amount": 240})
ok &= check("payment prompt", pay["prompt"]["show"] == "Rs 240 aaye. Kis cheez ke liye?", pay["prompt"]["show"])
d = call("POST", "/nlp/parse", {"text": "दो किलो चावल और तेल, शर्मा जी का", "pendingTxnId": pay["payment"]["txnId"]})["draft"]
ok &= check("UPI sale read-back", d["readback"]["show"] == "2 kg chawal, tel, Sharma ji, Rs 240, UPI. Sahi hai?", d["readback"]["show"])
ok &= check("reply 'haan' is yes", call("POST", "/nlp/reply", {"text": "हाँ"})["reply"] == "yes")
res = call("POST", "/entries", {"draft": d, "idempotencyKey": key()})
ok &= check("saved with bill", res["status"] == "saved" and res["billNo"], f'{res["status"]} {res.get("billNo")} · {res["message"]["show"]}')
receipt = call("GET", f'/bills/{res["billNo"]}/receipt')
ok &= check("receipt says PAID - UPI", "PAID - UPI" in receipt)
print(receipt)

# 2. Duplicate payment adds nothing (spec §9)
again = call("POST", "/entries", {"draft": d, "idempotencyKey": key()})
ok &= check("duplicate payment ignored", again["status"] == "duplicate")

# 3. Cash with no amount asks "Kitne rupaye?" (spec §9), then answer fills it
d = call("POST", "/nlp/parse", {"text": "Khata likh lo, cheeni, cash"})["draft"]
ok &= check("asks Kitne rupaye?", d["parsed"]["confirmation_question"] == "Kitne rupaye?", str(d["parsed"]["confirmation_question"]))
d = call("POST", "/nlp/followup", {"draft": d, "text": "200"})["draft"]
ok &= check("amount filled by follow-up", d["parsed"]["amount"] == 200 and not d["parsed"]["needs_confirmation"], d["readback"]["show"])
call("POST", "/entries", {"draft": d, "idempotencyKey": key()})

# 4. Correction "Nahi, 3 kilo" edits the draft
d = call("POST", "/nlp/parse", {"text": "do kilo daal 240 rupaye cash"})["draft"]
ok &= check("reply 'nahi, 3 kilo' is no", call("POST", "/nlp/reply", {"text": "nahi, 3 kilo"})["reply"] == "no")
d = call("POST", "/nlp/followup", {"draft": d, "text": "nahi, 3 kilo"})["draft"]
ok &= check("quantity corrected", d["parsed"]["items"][0]["quantity"] == 3, d["readback"]["show"])

# 5. Udhaar + bill shows NOT PAID with total owed; settlement reduces it
d = call("POST", "/nlp/parse", {"text": "Verma ji ko 350 ka saaman, udhaar"})["draft"]
res = call("POST", "/entries", {"draft": d, "idempotencyKey": key()})
bill = call("GET", f'/bills/{res["billNo"]}')
ok &= check("udhaar bill NOT PAID + total owed", bill["status"] == "udhaar" and bill["totalOwed"] == bill["previousBalance"] + 350, f'prev {bill["previousBalance"]} → owed {bill["totalOwed"]}')
d = call("POST", "/nlp/parse", {"text": "Sharma ji ne 300 cash diye"})["draft"]
res = call("POST", "/entries", {"draft": d, "idempotencyKey": key()})
ok &= check("settlement message", "baaki hai" in res["message"]["show"], res["message"]["show"])

# 6. Reminder + stock watch
d = call("POST", "/nlp/parse", {"text": "Tel kam ho toh bata dena"})["draft"]
res = call("POST", "/entries", {"draft": d, "idempotencyKey": key()})
ok &= check("stock watch → alert", any(a["item"] == "tel" for a in res["alerts"]), str([a["show"] for a in res["alerts"]]))

# 7. Restock adds stock + expense
d = call("POST", "/nlp/parse", {"text": "50 kilo chawal aaya, 2000 rupaye"})["draft"]
ok &= check("restock read-back", d["parsed"]["intent"] == "log_restock", d["readback"]["show"])
call("POST", "/entries", {"draft": d, "idempotencyKey": key()})

# 8. Question answered from data
r = call("POST", "/nlp/parse", {"text": "Is hafte sabse zyada kya bika?"})
ok &= check("query answered", r["answer"] is not None and "sabse zyada" in r["answer"]["show"], r["answer"]["show"] if r["answer"] else "")

# 9. Correction of a saved entry = reversal (bill cancelled)
d = call("POST", "/nlp/parse", {"text": "ek kilo cheeni 45 rupaye cash"})["draft"]
sale = call("POST", "/entries", {"draft": d, "idempotencyKey": key()})
d = call("POST", "/nlp/parse", {"text": "pichli entry galat hai"})["draft"]
call("POST", "/entries", {"draft": d, "idempotencyKey": key()})
ok &= check("reversed sale's bill cancelled", call("GET", f'/bills/{sale["billNo"]}')["status"] == "cancelled")

# 10. Dashboard totals equal ledger sum (spec §9)
for period in ["today", "week", "month"]:
    dash = call("GET", f"/dashboard?period={period}")
    led = call("GET", f"/ledger?period={period}")
    s = round(sum(r["amount"] or 0 for r in led["rows"] if r["type"] == "sale" and r["reversedBy"] is None), 2)
    ok &= check(f"dashboard == ledger ({period})", dash["sales"]["total"] == s, f'{dash["sales"]["total"]} vs {s}')

# 11. Bill delivery (mock WhatsApp)
res = call("POST", f'/bills/{bill["billNo"]}/deliver', {"channel": "whatsapp"})
ok &= check("WhatsApp bill sent (mock)", res["delivery"]["status"] == "sent (mock)")

print("\nALL PASS" if ok else "\nSOME CHECKS FAILED")
sys.exit(0 if ok else 1)
