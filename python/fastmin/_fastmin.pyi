from typing import overload

__all__ = ["minify_html", "minify_css", "minify_js", "_FLAGS"]

_Bytes = bytes | bytearray | memoryview

_FLAGS: list[str]

@overload
def minify_html(src: str, **options: bool) -> str: ...
@overload
def minify_html(src: _Bytes, **options: bool) -> bytes: ...
@overload
def minify_css(src: str, *, inline: bool = False) -> str: ...
@overload
def minify_css(src: _Bytes, *, inline: bool = False) -> bytes: ...
@overload
def minify_js(src: str, *, module: bool = False) -> str: ...
@overload
def minify_js(src: _Bytes, *, module: bool = False) -> bytes: ...
