#!/usr/bin/env python3
# обновить таблицу встроенных значков в src/icons.rs по папке assets/icons (запускать из корня prismshell-rs)
# refresh the built-in icon table in src/icons.rs from assets/icons (run from the prismshell-rs root)
import os, re
names = sorted(f[:-4] for f in os.listdir('assets/icons') if f.endswith('.svg'))
rows = "\n".join(f'    ("{n}", include_bytes!("../assets/icons/{n}.svg")),' for n in names)
src = open('src/icons.rs').read()
src = re.sub(r'(const BUILTIN: &\[\(&str, &\[u8\]\)\] = &\[\n).*?(\n\];)', lambda m: m.group(1) + rows + m.group(2), src, flags=re.S)
open('src/icons.rs', 'w').write(src)
print(len(names), "icons")
