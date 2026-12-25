# Test Fixtures

Generate the fixture files locally before running e2e checks:

```bash
# 1. Synthetic reference video (8s, 1280x720 test pattern)
ffmpeg -y -f lavfi -i "testsrc2=size=1280x720:rate=30:duration=8" \
       -f lavfi -i "sine=frequency=440:duration=8" \
       -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest \
       tests/fixtures/ref.mp4

# 2. Extract style / template style
./target/release/vidcraft extract tests/fixtures/ref.mp4 -o tests/fixtures/ref.style --depth visual_only
./target/release/vidcraft extract tests/fixtures/ref.mp4 -o tests/fixtures/tpl.style --depth template_only

# 3. Generate with materials
./target/release/vidcraft generate "测试视频生成" -s tests/fixtures/ref.style \
       -o tests/fixtures/out.mp4 --materials tests/fixtures/ref.mp4 --duration 8

# 4. Batch production
printf '比分2:1绝杀\n新品发布价格299\n' > tests/fixtures/batch_texts.txt
./target/release/vidcraft batch -s tests/fixtures/tpl.style \
       -t tests/fixtures/batch_texts.txt -o tests/fixtures/batch_out
```
