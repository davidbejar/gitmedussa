import sys, pefile
bad = False
for p in sys.argv[1:]:
    pe = pefile.PE(p)
    names = sorted({e.dll.decode() for e in pe.DIRECTORY_ENTRY_IMPORT})
    if hasattr(pe, "DIRECTORY_ENTRY_DELAY_IMPORT"):
        names += sorted({"(delay) " + e.dll.decode() for e in pe.DIRECTORY_ENTRY_DELAY_IMPORT})
    print("== " + p)
    for n in names:
        print("  " + n)
    for n in names:
        u = n.upper()
        if "VCRUNTIME" in u or "MSVCP" in u or "MSVCR" in u:
            print("FAIL: dynamic C++ runtime import " + n); bad = True
    crt = [n for n in names if n.upper().startswith("API-MS-WIN-CRT") or "UCRTBASE" in n.upper()]
    print("  UCRT imports present (ships with Windows): " + (", ".join(crt) or "none"))
sys.exit(1 if bad else 0)
