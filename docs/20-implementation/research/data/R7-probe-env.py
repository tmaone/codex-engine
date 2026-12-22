import sqlite3, sys

con = sqlite3.connect(":memory:")
print("python", sys.version.split()[0])
print("sqlite", sqlite3.sqlite_version)
opts = [r[0] for r in con.execute("pragma compile_options")]
print("fts5", "ENABLE_FTS5" in opts)
print("secure_delete_default", con.execute("pragma secure_delete").fetchone())
print("has_secure_delete_pragma_option", any("SECURE_DELETE" in o for o in opts))
