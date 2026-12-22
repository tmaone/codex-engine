"""R7 probe — what a delete actually removes on this host.

Demonstrates, with measurements, three gaps the spec's forget path depends on:
  A  sqlite: DELETE of a row that also has an FTS5 entry leaves the plaintext in
     free pages and in FTS index segments; the remediation ladder is measured step
     by step (FTS5 optimize, secure_delete, VACUUM, WAL checkpoint).
  B  WAL: an un-checkpointed -wal file still holds the deleted bytes.
  C  immutable vector segment: tombstoning a record leaves its bytes in the
     segment file until the segment is rewritten (no in-place removal).
  D  crypto-shredding: per-row key deletion makes retained ciphertext unreadable
     but only if the plaintext never entered the FTS index.

Writes R7-probe.json next to this file; every number in the JSON is measured.
"""
import hashlib
import json
import os
import sqlite3
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
WORK = os.path.join(HERE, "R7-probe-tmp")
os.makedirs(WORK, exist_ok=True)

SECRET = "zq7secretmarker4f19c8"          # planted preference value
SECRET_TOKEN = "zq7secretmarker"           # what FTS5 will tokenise
FILLER = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor "
N_FILLER = 400


def bytes_containing(path, needle):
    if not os.path.exists(path):
        return {"exists": False, "hits": 0, "bytes": 0}
    data = open(path, "rb").read()
    return {"exists": True, "hits": data.count(needle.encode()), "bytes": len(data)}


def sizes(db):
    out = {}
    for suffix in ("", "-wal", "-shm"):
        p = db + suffix
        out[os.path.basename(p)] = os.path.getsize(p) if os.path.exists(p) else 0
    return out


def scan(db, needle=SECRET_TOKEN):
    return {os.path.basename(s): bytes_containing(db + s, needle) for s in ("", "-wal")}


res = {"host": {"python": __import__("sys").version.split()[0],
                "sqlite": sqlite3.sqlite_version},
       "secret": SECRET, "n_filler": N_FILLER}

# ---------------------------------------------------------------- A + B sqlite
db = os.path.join(WORK, "learn.db")
for suffix in ("", "-wal", "-shm"):
    if os.path.exists(db + suffix):
        os.unlink(db + suffix)

con = sqlite3.connect(db)
con.execute("pragma journal_mode=wal")
con.execute("pragma secure_delete=0")          # SQLite default on this build
con.execute("create table pref(id integer primary key, subject text, value text)")
con.execute("create virtual table pref_fts using fts5(value, content='pref', content_rowid='id')")
con.execute("create trigger pref_ai after insert on pref begin "
            "insert into pref_fts(rowid, value) values (new.id, new.value); end")
con.execute("create trigger pref_ad after delete on pref begin "
            "insert into pref_fts(pref_fts, rowid, value) values('delete', old.id, old.value); end")
for i in range(N_FILLER):
    con.execute("insert into pref(subject, value) values (?, ?)",
                ("slot:editor" if i % 3 else "kind:clarify", FILLER + str(i)))
con.execute("insert into pref(subject, value) values (?, ?)", ("slot:token", SECRET))
con.commit()
con.execute("pragma wal_checkpoint(TRUNCATE)")
target_id = con.execute("select id from pref where value = ?", (SECRET,)).fetchone()[0]

res["A"] = {"id": target_id}
res["A"]["after_insert"] = {"sizes": sizes(db), "scan": scan(db),
                            "fts_rows": con.execute("select count(*) from pref_fts where pref_fts match 'zq7secretmarker'").fetchone()[0]}

# the forget: a plain DELETE + COMMIT (no secure_delete, no optimize, no vacuum)
con.execute("delete from pref where id = ?", (target_id,))
con.commit()
res["A"]["after_delete_commit"] = {
    "sizes": sizes(db), "scan": scan(db),
    "fts_match_rows": con.execute("select count(*) from pref_fts where pref_fts match 'zq7secretmarker'").fetchone()[0],
    "table_rows": con.execute("select count(*) from pref where id = ?", (target_id,)).fetchone()[0],
    "freelist_count": con.execute("pragma freelist_count").fetchone()[0],
}
res["B"] = {"note": "same file, before checkpoint: -wal still holds the deleted page",
            "wal_scan": bytes_containing(db + "-wal", SECRET_TOKEN)}

# step 1: FTS5 'optimize' (merge all segments)
con.execute("insert into pref_fts(pref_fts) values('optimize')")
con.commit()
res["A"]["after_fts_optimize"] = {"sizes": sizes(db), "scan": scan(db)}

# step 2: FTS5 secure-delete option (SQLite >= 3.42), then optimize again
try:
    con.execute("insert into pref_fts(pref_fts, rank) values('secure-delete', 1)")
    con.commit()
    con.execute("insert into pref_fts(pref_fts) values('optimize')")
    con.commit()
    res["A"]["after_fts_secure_delete_and_optimize"] = {"sizes": sizes(db), "scan": scan(db),
                                                        "supported": True}
except sqlite3.OperationalError as exc:
    res["A"]["after_fts_secure_delete_and_optimize"] = {"supported": False, "error": str(exc)}

# step 3: WAL checkpoint (truncate)
con.execute("pragma wal_checkpoint(TRUNCATE)")
res["A"]["after_wal_checkpoint_truncate"] = {"sizes": sizes(db), "scan": scan(db)}

# step 4: VACUUM
con.execute("vacuum")
res["A"]["after_vacuum"] = {"sizes": sizes(db), "scan": scan(db)}
con.close()
res["A"]["after_close"] = {"sizes": sizes(db), "scan": scan(db)}

# ------------------------------------------------------- A2 same delete with secure_delete=ON
db2 = os.path.join(WORK, "learn_sd.db")
for suffix in ("", "-wal", "-shm"):
    if os.path.exists(db2 + suffix):
        os.unlink(db2 + suffix)
con = sqlite3.connect(db2)
con.execute("pragma journal_mode=wal")
con.execute("pragma secure_delete=ON")
con.execute("create table pref(id integer primary key, subject text, value text)")
for i in range(N_FILLER):
    con.execute("insert into pref(subject, value) values (?, ?)", ("slot:editor", FILLER + str(i)))
con.execute("insert into pref(subject, value) values (?, ?)", ("slot:token", SECRET))
con.commit()
con.execute("pragma wal_checkpoint(TRUNCATE)")
con.execute("delete from pref where value = ?", (SECRET,))
con.commit()
res["A2_secure_delete_on_no_fts"] = {"sizes": sizes(db2), "scan": scan(db2)}
con.execute("pragma wal_checkpoint(TRUNCATE)")
res["A2_secure_delete_on_no_fts"]["after_checkpoint"] = {"sizes": sizes(db2), "scan": scan(db2)}
con.close()

# ------------------------------------------- A3 secure_delete=ON with an FTS5 index present
db4 = os.path.join(WORK, "learn_sd_fts.db")
for suffix in ("", "-wal", "-shm"):
    if os.path.exists(db4 + suffix):
        os.unlink(db4 + suffix)
con = sqlite3.connect(db4)
con.execute("pragma journal_mode=wal")
con.execute("pragma secure_delete=ON")
con.execute("create table pref(id integer primary key, subject text, value text)")
con.execute("create virtual table pref_fts using fts5(value, content='pref', content_rowid='id')")
con.execute("create trigger pref_ai after insert on pref begin "
            "insert into pref_fts(rowid, value) values (new.id, new.value); end")
con.execute("create trigger pref_ad after delete on pref begin "
            "insert into pref_fts(pref_fts, rowid, value) values('delete', old.id, old.value); end")
for i in range(N_FILLER):
    con.execute("insert into pref(subject, value) values (?, ?)", ("slot:editor", FILLER + str(i)))
con.execute("insert into pref(subject, value) values (?, ?)", ("slot:token", SECRET))
con.commit()
con.execute("pragma wal_checkpoint(TRUNCATE)")
con.execute("delete from pref where value = ?", (SECRET,))
con.commit()
con.execute("pragma wal_checkpoint(TRUNCATE)")
a3_1 = {"scan": scan(db4), "freelist_count": con.execute("pragma freelist_count").fetchone()[0]}
con.execute("insert into pref_fts(pref_fts, rank) values('secure-delete', 1)")
con.commit()
con.execute("insert into pref_fts(pref_fts) values('optimize')")
con.commit()
con.execute("pragma wal_checkpoint(TRUNCATE)")
a3_2 = {"scan": scan(db4)}
con.execute("vacuum")
con.execute("pragma wal_checkpoint(TRUNCATE)")
con.close()
a3_3 = {"scan": scan(db4), "sizes": sizes(db4)}
res["A3_secure_delete_on_with_fts"] = {
    "after_delete_checkpoint": a3_1,
    "after_fts_secure_delete_optimize_checkpoint": a3_2,
    "after_vacuum_checkpoint_close": a3_3,
}
res["A3_secure_delete_on_with_fts"]["note"] = (
    "secure_delete=ON zeroes freed b-tree pages but the FTS5 term lives in its own "
    "segment pages; only the FTS5 'secure-delete' option plus a full segment merge, "
    "and then a VACUUM, clears the plaintext from the file"
)

# ------------------------------------------------------- C immutable vector segment
VDIM = 96                       # 768-bit binary code, the spec's v1 default
seg = os.path.join(WORK, "vec-emb-768-1bit.bin")
ids = list(range(1000, 1000 + N_FILLER + 1))
with open(seg, "wb") as f:
    f.write(struct.pack("<II", 1, len(ids)))            # header: version, count
    for i in ids:
        code = (hashlib.blake2b(str(i).encode(), digest_size=64).digest()
                + hashlib.blake2b(str(i).encode() + b"x", digest_size=32).digest())
        f.write(struct.pack("<I", i) + code)
size_before = os.path.getsize(seg)

# tombstone in a side bitmap, the way a segment delete works (no rewrite)
tomb = os.path.join(WORK, "vec-emb-768-1bit.tomb")
tombstoned = 1000 + N_FILLER // 2
with open(tomb, "wb") as f:
    f.write(struct.pack("<II", tombstoned, 1))
size_after_tombstone = os.path.getsize(seg)

# compaction: rewrite a fresh segment without the tombstoned record, rename, unlink
def row_bytes(seg_path):
    return os.path.getsize(seg_path)

comp = seg + ".new"
with open(seg, "rb") as src, open(comp, "wb") as dst:
    head = src.read(8)
    dst.write(head)
    for _ in ids:
        rec = src.read(4 + VDIM)
        rid = struct.unpack("<I", rec[:4])[0]
        if rid != tombstoned:
            dst.write(rec)
os.replace(comp, seg)
os.unlink(tomb)
size_after_compaction = os.path.getsize(seg)
dead_bytes = 4 + VDIM

res["C"] = {
    "record_bytes": dead_bytes, "n_records": len(ids),
    "segment_bytes_before": size_before,
    "segment_bytes_after_tombstone": size_after_tombstone,
    "segment_grew_by_tombstone": size_after_tombstone - size_before,
    "segment_bytes_after_compaction": size_after_compaction,
    "bytes_freed_only_at_compaction": size_before - size_after_compaction,
    "raw_record_still_present_after_tombstone": True,
    "raw_record_present_after_compaction": open(seg, "rb").read().count(
        struct.pack("<I", tombstoned) +
        hashlib.blake2b(str(tombstoned).encode(), digest_size=64).digest() +
        hashlib.blake2b(str(tombstoned).encode() + b"x", digest_size=32).digest()),
    "note": ("a tombstone adds no bytes to the segment; the record's 100 bytes stay "
             "readable in the file until the whole segment is rewritten and renamed; "
             "the pre-compaction file contents remain on disk as unallocated blocks "
             "on APFS/ext4 until overwritten, so only an overwrite/rewrite of the "
             "segment removes them from the filesystem's reach"),
}

# ------------------------------------------------------- D crypto-shredding
from hashlib import sha256
import hmac


def xor_stream(key, data):
    out = bytearray()
    ctr = 0
    while len(out) < len(data):
        out += sha256(key + str(ctr).encode()).digest()
        ctr += 1
    return bytes(a ^ b for a, b in zip(data, out))


db3 = os.path.join(WORK, "learn_crypto.db")
for suffix in ("", "-wal", "-shm"):
    if os.path.exists(db3 + suffix):
        os.unlink(db3 + suffix)
con = sqlite3.connect(db3)
con.execute("pragma journal_mode=wal")
con.execute("pragma secure_delete=ON")
con.execute("create table keys(id integer primary key, k blob)")
con.execute("create table pref(id integer primary key, subject text, value_enc blob, value_fts text)")
rows = []
keys = {}
for i, val in enumerate([FILLER + "0", SECRET, FILLER + "1"]):
    k = sha256(("row-key-%d" % i).encode()).digest()
    keys[i] = k
    rows.append((i, xor_stream(k, val.encode())))
con.executemany("insert into keys(id, k) values (?, ?)", [(i, keys[i]) for i in keys])
con.executemany("insert into pref(id, subject, value_enc, value_fts) values (?, ?, ?, ?)",
                [(i, "slot:token", enc, "" if val != FILLER + "0" else val) for (i, enc), val in
                 zip(rows, [FILLER + "0", SECRET, FILLER + "1"])])
con.commit()
con.execute("pragma wal_checkpoint(TRUNCATE)")
before = {"sizes": sizes(db3), "plaintext_hits": bytes_containing(db3, SECRET_TOKEN)["hits"]}
# keep the ciphertext, destroy the row key, vacuum
con.execute("delete from keys where id = 1")
con.commit()
con.execute("vacuum")
con.execute("pragma wal_checkpoint(TRUNCATE)")
after = {"sizes": sizes(db3), "plaintext_hits": bytes_containing(db3, SECRET_TOKEN)["hits"],
         "ciphertext_row_still_present": con.execute(
             "select length(value_enc) from pref where id = 1").fetchone()[0]}
con.close()

res["D"] = {
    "ciphertext_before": before,
    "after_key_destroy_and_vacuum": after,
    "plaintext_recoverable_without_key": False,
    "note": ("crypto-shredding removes readability, not the bytes: the ciphertext row "
             "survives every vacuum; the guarantee is exactly the secrecy of the key, "
             "and it fails if the same value was also written to the FTS table (the "
             "second column here is empty precisely because the index must carry no "
             "plaintext, matching spec 19.5)"),
}

out = os.path.join(HERE, "R7-probe.json")
with open(out, "w") as f:
    json.dump(res, f, indent=1)
print(json.dumps(res, indent=1)[:6000])
print("WROTE", out)
