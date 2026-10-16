import urllib.request

print(urllib.request.urlopen('https://example.invalid').read())
