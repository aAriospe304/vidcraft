# Beat-sync fixtures

Small synthetic clips used to verify the 卡点 pipeline without shipping copyrighted music:

```bash
# 120 BPM kick + 8th-note hats, 8 s
ffmpeg -y -f lavfi -i "aevalsrc='if(lt(mod(t\,0.5)\,0.07)\, 0.9*sin(2*PI*80*t)*exp(-mod(t\,0.5)*45)\, 0) + if(lt(mod(t+0.25\,0.5)\,0.03)\, 0.25*sin(2*PI*6000*t)*exp(-mod(t+0.25\,0.5)*90)\, 0)':s=44100:d=8" -ac 1 music120.wav

# voiceover stand-in: three "phrases" (gated noise) with pauses
ffmpeg -y -f lavfi -i "aevalsrc='if(between(t\,0.6\,1.6)+between(t\,2.3\,3.6)+between(t\,4.4\,5.6)\, 0.35*(random(1)-0.5)*(0.6+0.4*sin(2*PI*4.5*t))\, 0)':s=44100:d=6.5" -ac 1 voiceover.wav

vidcraft beats music120.wav
# → bpm 120.0 / interval 0.500 / 16 beats / confidence 0.78

vidcraft cutlist --bgm music120.wav --voiceover voiceover.wav --beats-per-cut 4
# → Hybrid: every interior cut on a beat

vidcraft generate "配音卡点" -s ../../demo/demo.style -o out.mp4 \
  --materials ../../demo/user1.mp4 ../../demo/user2.mp4 \
  --bgm music120.wav --voiceover voiceover.wav --beats-per-cut 4 --duration 6 \
  --line "先热锅" --line "再下油" --line "最后翻炒"
# → 4 shots / 3-3 cuts on beat / similarity ≈ 0.96 / voice at −23 dB, pauses at −37 dB

`*.wav`, `*.mp4` are gitignored — regenerate them with the commands above.
