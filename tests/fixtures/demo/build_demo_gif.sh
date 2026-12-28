#!/usr/bin/env bash
# Build the README demo GIF: reference → .style card → your footage → generated result
set -euo pipefail

cd "$(dirname "$0")"
FONT="C\\:/Windows/Fonts/msyh.ttc"
FONTB="C\\:/Windows/Fonts/msyhbd.ttc"
W=640
H=1138
FPS=12
OUT=segments
rm -rf "$OUT"; mkdir -p "$OUT"

cap() { # caption text, y offset
  echo "drawtext=fontfile='${FONT}':text='$1':fontcolor=white:fontsize=30:x=(w-text_w)/2:y=h-$2:box=1:boxcolor=black@0.55:boxborderw=14"
}

brand() {
  echo "drawtext=fontfile='${FONTB}':text='VidCraft':fontcolor=white@0.9:fontsize=24:x=22:y=22:box=1:boxcolor=black@0.35:boxborderw=10"
}

norm() { # input, duration, caption
  ffmpeg -y -v error -t "$2" -i "$1" -vf \
    "scale=${W}:${H}:force_original_aspect_ratio=increase,crop=${W}:${H},fps=${FPS},$(cap "$3" 120),$(brand)" \
    -an -c:v libx264 -pix_fmt yuv420p -preset veryfast "$OUT/$4"
}

# ① reference video
norm ref.mp4 3.0 "① 参考视频 · 任意你喜欢的风格" s1.mp4

# ② extracted .style card
ffmpeg -y -v error -f lavfi -i "color=c=0x0d1117:s=${W}x${H}:d=2.0:r=${FPS}" -vf "\
drawtext=fontfile='${FONTB}':text='② 提取出 .style':fontcolor=white:fontsize=46:x=(w-text_w)/2:y=380,\
drawtext=fontfile='${FONT}':text='节奏 2.0s\/切 · 暖色 0.58':fontcolor=0x00D4FF:fontsize=30:x=(w-text_w)/2:y=470,\
drawtext=fontfile='${FONT}':text='饱和 0.68 · 对比 0.99 · BPM 103':fontcolor=0x00D4FF:fontsize=30:x=(w-text_w)/2:y=520,\
drawtext=fontfile='${FONT}':text='竖屏 9x16 · 转场 0.3s · 64 类博主之一':fontcolor=0x8B949E:fontsize=26:x=(w-text_w)/2:y=575,\
$(brand)" \
  -an -c:v libx264 -pix_fmt yuv420p -preset veryfast "$OUT/s2.mp4"

# ③ your own footage (flat / cool)
norm user1.mp4 2.5 "③ 你的素材 · 平淡、偏冷" s3.mp4

# ④ generated result (same style)
norm demo_out.mp4 3.5 "④ 生成结果 · 同风格复刻" s4.mp4

# concat
: > "$OUT/list.txt"
for f in s1 s2 s3 s4; do echo "file '$f.mp4'" >> "$OUT/list.txt"; done
ffmpeg -y -v error -f concat -safe 0 -i "$OUT/list.txt" -c copy "$OUT/demo_full.mp4"

# palette-optimised GIF (< 10 MB)
ffmpeg -y -v error -i "$OUT/demo_full.mp4" -vf \
  "fps=10,scale=400:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=64:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4" \
  -loop 0 ../../../docs/demo.gif

ls -la ../../../docs/demo.gif "$OUT/demo_full.mp4"
ffprobe -v error -show_entries format=duration -of csv=p=0 "$OUT/demo_full.mp4"