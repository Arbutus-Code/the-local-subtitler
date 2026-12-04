export const sampleSrt = `1
00:00:01,000 --> 00:00:03,500
The room tone settles first.

2
00:00:04,000 --> 00:00:06,250
Then a voice becomes a waveform.

3
00:00:06,500 --> 00:00:09,000
Timing turns that motion
into structured lines.

4
00:00:10,000 --> 00:00:12,500 X1:8 X2:40 Y1:12 Y2:35
<i>Accessible captions carry the meaning forward.</i>
`

export const sampleVtt = `WEBVTT

00:00:01.000 --> 00:00:03.500
The room tone settles first.

00:00:04.000 --> 00:00:06.250 line:80% align:center
<v Narrator>Then a voice becomes a waveform.</v>

00:00:06.500 --> 00:00:09.000
Timing turns that motion
into structured lines.
`

export const sampleSbv = `0:00:01.000,0:00:03.500
The room tone settles first.

0:00:04.000,0:00:06.250
Then a voice becomes a waveform.

0:00:06.500,0:00:09.000
Timing turns that motion
into structured lines.
`

export const sampleTtml = `<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling">
  <body>
    <div>
      <p begin="00:00:01.000" end="00:00:03.500">The room tone settles first.</p>
      <p begin="00:00:04.000" end="00:00:06.250">Then a <span tts:fontStyle="italic">voice</span> becomes a waveform.</p>
      <p begin="00:00:06.500" end="00:00:09.000">Timing turns that motion<br/>into structured lines.</p>
    </div>
  </body>
</tt>
`

export const sampleAss = `[Script Info]
Title: The Local Subtitler sample
ScriptType: v4.00+

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,20,&H00FFFFFF,&H00FFFFFF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,The room tone settles first.
Dialogue: 0,0:00:04.00,0:00:06.25,Default,,0,0,0,,Then a {\\i1}voice{\\i0} becomes a waveform.
Dialogue: 0,0:00:06.50,0:00:09.00,Default,,0,0,0,,Timing turns that motion\\Ninto structured lines.
`
