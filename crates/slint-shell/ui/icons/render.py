from pathlib import Path
here = Path(__file__).resolve().parent
keys = ["INK","MUTED","BLUE","GREEN","RED","SURFACE"]
fills = ["BLUE_FILL","GREEN_FILL","RED_FILL","ROW_WASH"]
themes = {
    "office_mac": (["#3B4046","#8A929A","#2F7AC4","#2D8A57","#C84B4B","#FFFFFF"],
                   [("#2F7AC4","0.16"),("#2D8A57","0.16"),("#C84B4B","0.15"),("#8A929A","0.09")]),
    "office_mono": (["#42464B","#8C9197","#42464B","#42464B","#42464B","#FFFFFF"], None),
}
for name,(colors,washes) in themes.items():
    m = {f"__{k}__": v for k,v in zip(keys,colors)}
    for i,k in enumerate(fills):
        m[f'fill="__{k}__"'] = f'fill="{washes[i][0]}" fill-opacity="{washes[i][1]}"' if washes else 'fill="none"'
    n = 0
    for p in sorted((here/"office").rglob("*.svg")):
        t = p.read_text(encoding="utf-8")
        for k,v in m.items(): t = t.replace(k,v)
        assert "__" not in t, f"未替换的占位符: {p}"
        d = here/name/p.relative_to(here/"office"); d.parent.mkdir(parents=True, exist_ok=True)
        d.write_text(t, encoding="utf-8"); n += 1
    print(name, n)
