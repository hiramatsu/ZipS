#!/usr/bin/env python3
"""ZipSのアプリアイコンSVGを生成する。

macOSスタイルの角丸スクエア + 金属質のジッパー(ファスナー)モチーフ。
歯の繰り返しがあるためスクリプトで生成している。
出力: assets/icon.svg (1024x1024)
"""

CX = 512  # 中心線

parts = []
parts.append(
    '<svg width="1024" height="1024" viewBox="0 0 1024 1024" '
    'xmlns="http://www.w3.org/2000/svg">'
)

# ---- 定義 ----
parts.append("""<defs>
  <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#6F7CFF"/>
    <stop offset="0.55" stop-color="#4A53DC"/>
    <stop offset="1" stop-color="#2A2D9C"/>
  </linearGradient>
  <radialGradient id="gloss" cx="0.5" cy="0.0" r="1.0">
    <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.30"/>
    <stop offset="0.45" stop-color="#FFFFFF" stop-opacity="0.06"/>
    <stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/>
  </radialGradient>
  <linearGradient id="toothMetal" x1="0" y1="0" x2="1" y2="0">
    <stop offset="0" stop-color="#FDFEFF"/>
    <stop offset="0.5" stop-color="#D7E0EE"/>
    <stop offset="1" stop-color="#A8B6CE"/>
  </linearGradient>
  <linearGradient id="sliderMetal" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#F4F8FE"/>
    <stop offset="0.5" stop-color="#C9D4E6"/>
    <stop offset="1" stop-color="#8E9DB8"/>
  </linearGradient>
  <filter id="drop" x="-30%" y="-30%" width="160%" height="160%">
    <feDropShadow dx="0" dy="10" stdDeviation="14" flood-color="#000028" flood-opacity="0.40"/>
  </filter>
  <filter id="dropSoft" x="-30%" y="-30%" width="160%" height="160%">
    <feDropShadow dx="0" dy="5" stdDeviation="6" flood-color="#000028" flood-opacity="0.30"/>
  </filter>
  <clipPath id="squircle">
    <rect x="100" y="100" width="824" height="824" rx="184"/>
  </clipPath>
</defs>""")

# ---- 背景の角丸スクエア ----
parts.append('<rect x="100" y="100" width="824" height="824" rx="184" fill="url(#bg)"/>')

# 以降の要素はスクエア内にクリップ
parts.append('<g clip-path="url(#squircle)">')

# ---- ジッパーのテープ(布部分) ----
parts.append(f'<rect x="{CX - 95}" y="100" width="190" height="824" fill="#161B66" opacity="0.45"/>')
# ステッチ(縫い目)
for x in (CX - 110, CX + 110):
    parts.append(
        f'<line x1="{x}" y1="110" x2="{x}" y2="914" stroke="#FFFFFF" stroke-opacity="0.28" '
        'stroke-width="7" stroke-dasharray="22 16" stroke-linecap="round"/>'
    )

# ---- 閉じた部分の継ぎ目(スライダーの上) ----
parts.append(
    f'<line x1="{CX}" y1="104" x2="{CX}" y2="215" stroke="#141A5E" '
    'stroke-width="9" stroke-linecap="round" opacity="0.85"/>'
)
parts.append(
    f'<line x1="{CX - 7}" y1="104" x2="{CX - 7}" y2="210" stroke="#FFFFFF" '
    'stroke-opacity="0.18" stroke-width="3"/>'
)

# ---- ジッパーの歯(スライダーの下から左右交互にかみ合う) ----
TOOTH_W, TOOTH_H, RX, PITCH = 64, 44, 10, 72
parts.append('<g filter="url(#dropSoft)">')
for i, y in enumerate(range(540, 900, PITCH // 2)):
    if i % 2 == 0:  # 左の歯
        x = CX - TOOTH_W + 6
    else:  # 右の歯
        x = CX - 6
    parts.append(
        f'<rect x="{x}" y="{y}" width="{TOOTH_W}" height="{TOOTH_H}" rx="{RX}" '
        'fill="url(#toothMetal)" stroke="#4A5670" stroke-opacity="0.45" stroke-width="2.5"/>'
    )
parts.append('</g>')

parts.append('</g>')  # clip終わり

# ---- スライダー本体と引き手(クリップ外に描いてはみ出し感を出さない=内側に収める) ----
parts.append('<g filter="url(#drop)">')
# テープ入口のブリッジ
parts.append(f'<rect x="{CX - 52}" y="172" width="104" height="44" rx="16" fill="url(#sliderMetal)" stroke="#46536E" stroke-opacity="0.5" stroke-width="3"/>')
# 本体(下に向かってすぼまる)
parts.append(
    f'<path d="M {CX - 84} 206 H {CX + 84} '
    f'Q {CX + 92} 206 {CX + 88} 230 L {CX + 60} 330 '
    f'Q {CX} 362 {CX - 60} 330 L {CX - 88} 230 '
    f'Q {CX - 92} 206 {CX - 84} 206 Z" '
    'fill="url(#sliderMetal)" stroke="#46536E" stroke-opacity="0.5" stroke-width="3"/>'
)
# 本体の溝
parts.append(f'<rect x="{CX - 34}" y="240" width="68" height="22" rx="11" fill="#5E6C88" opacity="0.55"/>')
# 引き手のコネクタ
parts.append(f'<rect x="{CX - 13}" y="338" width="26" height="64" rx="12" fill="url(#sliderMetal)" stroke="#46536E" stroke-opacity="0.5" stroke-width="3"/>')
# 引き手のリング
parts.append(
    f'<circle cx="{CX}" cy="455" r="56" fill="none" stroke="url(#sliderMetal)" stroke-width="30"/>'
)
parts.append(f'<circle cx="{CX}" cy="455" r="71" fill="none" stroke="#46536E" stroke-opacity="0.5" stroke-width="3"/>')
parts.append(f'<circle cx="{CX}" cy="455" r="41" fill="none" stroke="#46536E" stroke-opacity="0.5" stroke-width="3"/>')
parts.append('</g>')

# ---- 上面の光沢 ----
parts.append('<rect x="100" y="100" width="824" height="824" rx="184" fill="url(#gloss)"/>')
# 内側の縁取りハイライト
parts.append('<rect x="103" y="103" width="818" height="818" rx="181" fill="none" stroke="#FFFFFF" stroke-opacity="0.18" stroke-width="4"/>')

parts.append('</svg>')

with open("assets/icon.svg", "w") as f:
    f.write("\n".join(parts))
print("assets/icon.svg を生成しました")
