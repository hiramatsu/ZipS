# zips — macOS向けZipアーカイバー

Rust製のZipアーカイバーです。macOSでの利用を想定し、`.DS_Store` や `__MACOSX`、`._*`(AppleDouble)といったシステムファイルをデフォルトで除外します。日本語ファイル名文字化けに対応しています。

## ビルド

```sh
cargo build --release
# GUI: target/release/zips
# CLI: target/release/zips-cli
```

## GUI

```sh
./scripts/make-app.sh   # dist/ZipS.app を組み立てる (アイコン付き)
open dist/ZipS.app
```

開発中は `cargo run --bin zips` でも起動できます(その場合Dockアイコンは表示されません)。

アイコンを変更する場合は [assets/gen_icon.py](assets/gen_icon.py) を編集して再生成します:

```sh
python3 assets/gen_icon.py                    # assets/icon.svg を生成
# icon.svg から各サイズを書き出して iconutil で assets/AppIcon.icns を再作成
```

- ウィンドウにファイルやフォルダを**ドラッグ&ドロップするだけで圧縮**します
- 1つのアイテムをドロップ → `名前.zip`、複数を同時にドロップ → `アーカイブ.zip` にまとめます
- デフォルトでは**ドロップ元と同じディレクトリ**にZipを作成します
- 完了後は「Finderで表示」ボタンで作成したZipへジャンプできます

### 設定画面(右上の「⚙ 設定」)

| 項目 | 内容 | デフォルト |
|---|---|---|
| 出力先 | 元のファイルと同じディレクトリ / 固定フォルダ | 同じディレクトリ |
| 圧縮レベル | 0(無圧縮)〜9 | 6 |
| システムファイルを除外 | `.DS_Store` などを含めるかどうか | 除外する |
| 同名Zipがある場合 | 自動リネーム(`名前 2.zip`)/ 上書き | 自動リネーム |

設定は自動的に保存され、次回起動時も維持されます。

## CLI

### アーカイブの作成

```sh
zips-cli create archive.zip ファイルやフォルダ...
zips-cli c archive.zip プロジェクト/            # エイリアス
zips-cli create archive.zip src/ -l 9          # 圧縮レベル指定 (0-9, 0=無圧縮)
zips-cli create archive.zip src/ --all         # .DS_Storeなども含める
```

### アーカイブの展開

```sh
zips-cli extract archive.zip                   # カレントディレクトリに展開
zips-cli x archive.zip -d 展開先/              # 展開先を指定
zips-cli extract archive.zip -f                # 既存ファイルを上書き
zips-cli extract archive.zip --all             # __MACOSXなども展開する
```

### 内容の一覧表示

```sh
zips-cli list archive.zip
zips-cli ls archive.zip
```

## 特徴

- **macOSシステムファイルの自動除外** — `.DS_Store`、`__MACOSX`、`._*` などを作成時・展開時ともにスキップ(`--all` で含められます)
- **日本語ファイル名対応** — UTF-8フラグなしでUTF-8名を格納する `ditto` 製のZipも文字化けせず展開できます
- **シンボリックリンクの保持** — リンクを実体化せずリンクとして保存・復元します
- **Unixパーミッションの保持** — 実行権限などをそのまま復元します
- **Zip Slip対策** — `../` や絶対パスを含む不正なエントリは展開せずスキップします
- **4GB超のファイル対応** — Zip64を自動で使用します

macOS標準の `unzip` / `ditto` / アーカイブユーティリティと相互運用できます。
