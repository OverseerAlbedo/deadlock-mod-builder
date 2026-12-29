"""The error for what the user can correct in a file or a choice.

Its text is written for the user: the app shows it as the message (`blender.rs`
execute) and `refusalTexts.ts` holds its Chinese. Any other error, also a
ValueError of our own about the inside of a conversion, stays the failure of a tool.
"""


class Refused(ValueError):
    pass
