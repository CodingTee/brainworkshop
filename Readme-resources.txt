Brain Workshop allows you to add your own sound sets, image sets, and music.
Each session uses a pool of eight items per set. If a folder has fewer than
eight files, the missing slots are filled by repeating existing files; if it
has more than eight, a random subset of eight is chosen each session.

To add a new sound set, create a subfolder under res/sounds/ with the name
you would like to see in the Brain Workshop sound selection screen. Sound
files can be in wav, ogg, mp3, flac, or m4a format. Audio is decoded natively,
so no external codec package is required. The filename of each sound file
(minus the extension) is used as the visual label for that stimulus in
combination N-back modes. All existing sound sets can be modified or deleted.

To add a new image set, create a subfolder under res/sprites/ and add your
image files there. The images should be square .png, .jpg, .gif, or .bmp files
of any size (the program scales them appropriately), but 256 pixels is a good
tradeoff between size and quality. The sprites are processed for the color
n-back task by applying a colored filter, so the images should be mostly white
clipart-style shapes with a transparent background. To reduce pixellation,
the edges of the shapes are slightly blended into the transparent background
using the alpha channel. Note that the 'colored-squares' image set is treated
specially and is stored in the 'misc' folder instead of 'sprites'.

To add new music, drop an audio file into one of the subfolders of res/music.
The same wav, ogg, mp3, flac, and m4a formats are supported, and files can be
of any length.
