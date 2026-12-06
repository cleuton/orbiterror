# Opening film

| | |
| --- | --- |
| File | `intro.mp4` |
| Title | orbiterror.com opening |
| Author | Cleuton Sampaio |
| Created | 2026-12-05 |
| Origin | Supplied by the author for this game |
| Licence | All rights reserved by the author; used in this game with permission |

The Apache licence of the source code does not cover this film.

The game reads an MP4 file with Motion JPEG video and MP3 sound. The file was
made from the original film with:

```
ffmpeg -i cutscene-original.mp4 -vf "scale=960:-2,fps=24" -c:v mjpeg -q:v 5 -pix_fmt yuvj420p -c:a libmp3lame -ar 48000 -ac 2 -b:a 160k assets/video/intro.mp4
```

Without the file the game opens on the menu.
