"""json.sf's reader and writer against Python's: random documents, and broken ones that must be refused.

    python bench/tasks/json_check.py SURF [-O3 ...]"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent.parent / "target" / "json_check"
MAIN = r"""fn main(argc: int, argv: **u8) -> int {
    make_pairs();
    let text: *u8 = malloc(4000000);
    let size: i64 = 0;
    loop { let n = getchar(); if n < 0 || n == 1 {
        if size > 0 {
            memset(text + size, 0, 16);
            let d = parse(text, size);
            if d.root == null { puts("refused"); } else {
                start = malloc(16500); room = start + 16500;
                let end = write(d); *end = 0; puts(start); free(start); free(d.root); free(d.undone);
            }
        }
        size = 0; if n < 0 { break; } }
        else { text[size] = n; size += 1; } }
    return 0;
}
"""
import json,random,subprocess
OUT.mkdir(parents=True, exist_ok=True)
source = (HERE / "json.sf").read_text(encoding="utf-8").replace("fn main(argc", "fn main_was(argc") + MAIN
(OUT / "check.sf").write_text(source, encoding="utf-8")
subprocess.run([str(Path(sys.argv[1]).resolve()), *sys.argv[2:], "-o", str(OUT / "check.exe"), str(OUT / "check.sf")], check=True)
random.seed(5)
def val(d):
    r=random.random()
    if d<5 and r<.25: return [val(d+1) for _ in range(random.randrange(5))]
    if d<5 and r<.5: return {txt():val(d+1) for _ in range(random.randrange(5))}
    return random.choice([None,True,False,random.randrange(-5,5),random.randrange(-2**63,2**63),random.randrange(2**34),random.random(),round(random.uniform(-1e5,1e5),random.randrange(1,8)),random.uniform(-1,1)*10**random.randrange(-300,300),float(random.randrange(10**6)),txt(),txt(),txt()*random.choice([1,1,300])])
def txt(): return ''.join(random.choice('abcdefgh XYZ"\\/\n\t\x01\x1f\x7féλ漢😀') for _ in range(random.randrange(0,40)))
docs=[]
for _ in range(3000):
    v=val(0); docs.append(json.dumps(v,ensure_ascii=random.random()<.5,indent=random.choice([None,None,1]),separators=random.choice([None,(',',':')])))
docs.append('['*999+']'*999)
bad=['[','{','[1,]','{"a":1,}','{"a"}','01','1.','-','"a','"\\x"','"\x02"','[1 2]','tru','nul','1e','"\\ud800"','{1:2}','[1]]','','  ',']','.5','+1','"\\u12"','['*1002+']'*1002]
bad_raw=[b'"\xc0\x80"',b'"\xed\xa0\x80"',b'"\xff"',b'"\xe2\x82"',b'"\xf4\x90\x80\x80"']
raw=[d.encode() for d in docs]+[b.encode() for b in bad if b]+bad_raw
out=subprocess.run([str(OUT / "check.exe")],input=b'\x01'.join(raw).replace(b'\r',b''),capture_output=True).stdout.replace(b'\r\n',b'\n').split(b'\n')
wrong=0
for d,o in zip(docs,out):
    try: ok=repr(json.loads(o.decode()))==repr(json.loads(d))
    except Exception as e: ok=False
    if not ok:
        wrong+=1
        if wrong<9: print(next(((a,b) for a,b in zip(repr(json.loads(d)).split(","),repr(json.loads(o.decode())).split(",")) if a!=b),d[:99]))
nb=len(raw)-len(docs)
print(len(docs),'documents,',wrong,'wrong;',nb,'bad ones, refused:',sum(o==b'refused' for o in out[len(docs):len(docs)+nb]))
for r,o in zip(raw[len(docs):],out[len(docs):]):
    if o!=b'refused': print(r[:40],o[:40])
sys.exit(wrong > 0 or any(o != b"refused" for o in out[len(docs):len(docs) + nb]))
