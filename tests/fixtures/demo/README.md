# Demo reproduction

The README demo GIF (`docs/demo.gif`) is a **real** VidCraft run, not a mockup.
Here is exactly how it was produced, so anyone can regenerate it.

## 1. Generate the three source clips

Any clips work. The demo used three 5-second vertical clips generated with a
text-to-video model (`Xing-Video2.1`, 720x1280):

| file | prompt |
|---|---|
| `ref.mp4` | *Cinematic extreme close-up: ramen noodles lifted from a steaming bowl with chopsticks, steam curling in warm tungsten light, dark rustic wooden table, shallow depth of field, slow deliberate motion, rich warm amber color grade, film-like grain, vertical short-video framing* |
| `user1.mp4` | *Handheld phone footage: pasta being tossed in a stainless pan with tomato sauce, flat neutral daylight from a window, plain white kitchen wall, slightly cool white balance, minimal contrast, ordinary amateur look, vertical framing* |
| `user2.mp4` | *Handheld phone footage: dumplings being placed into a bamboo steamer, flat neutral daylight, plain light-grey kitchen counter, cool white balance, low contrast, amateur look, vertical framing* |

`user1` / `user2` are intentionally flat and cool so the style transfer is visible.

## 2. Extract the style (offline, no API key)

```bash
vidcraft extract tests/fixtures/demo/ref.mp4 -o tests/fixtures/demo/demo.style --depth full
# → 6.8 s, confidence 0.78, warm 0.58 / saturation 0.68 / contrast 0.99 / BPM 103
```

## 3. Generate in that style from the user footage

```bash
# two shots so both user clips are used (average shot 2s in the tuned style)
python -c "import json;p='tests/fixtures/demo/demo.style';s=json.load(open(p));s['rhythm']['avg_shot_duration_sec']=2.0;s['rhythm']['cut_frequency_per_min']=30.0;json.dump(s,open(p,'w'),ensure_ascii=False,indent=2)"

vidcraft generate "沉浸式下厨" \
  -s tests/fixtures/demo/demo.style \
  -o tests/fixtures/demo/demo_out.mp4 \
  --materials tests/fixtures/demo/user1.mp4 tests/fixtures/demo/user2.mp4 \
  --platform douyin --duration 4
# → similarity 98.4%, 1 review round, 1080x1920
```

## 4. Build the captioned GIF

```bash
bash tests/fixtures/demo/build_demo_gif.sh   # writes docs/demo.gif
```

The script stitches: ① reference clip → ② `.style` card with the extracted values →
③ the flat/cool user clip → ④ the generated clip, with `drawtext` captions, then
palette-optimises to a ~6 MB GIF.
