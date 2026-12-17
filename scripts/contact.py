"""Locate a playable attack in a finished mono PCM16 one-shot, in native frames."""
import array
import sys
import wave


def contact_frame(pcm, rate, group):
    """End the preparatory motion at the first strong body or bright edge.

    Inspect at most 110 ms. Normalise the body and first difference separately
    so a quiet pluck over a slowly rising fundamental still counts. A later
    peak cannot displace the first clear hit. Keep a millisecond of approach
    and start close to a zero crossing for the sampler's attack envelope.
    """
    width = round(rate * 0.003)
    size = min(len(pcm), round(rate * 0.110))
    if size < width:
        raise ValueError("Incomplete attack")
    body = [0]
    edge = [0]
    previous = 0
    for i in range(size):
        x = int(pcm[i])
        body.append(body[-1] + x * x)
        edge.append(edge[-1] + (x - previous) ** 2)
        previous = x
    first = firm = size
    soft = group in {"MALLETS", "TENOR", "HARMON"}
    for band in (body, edge):
        power = [band[i+width] - band[i] for i in range(size-width+1)]
        peak = max(power)
        if not peak:
            raise ValueError("Silent attack")
        first = min(first, next(i for i, x in enumerate(power) if 4 * x >= peak))
        if soft:
            firm = min(firm, next(i for i, x in enumerate(power) if 400 * x >= 169 * peak))
    # A gradual approach can reach half strength long before the
    # tongue or mallet speaks. Allow up to 6 ms towards 65% RMS.
    # An initial impact must survive even when the body peaks later.
    if soft and first > 2 * round(rate * .001):
        first = min(firm, first + round(rate * .006))
    start = max(0, first - round(rate * .001))
    if start <= round(rate * .001):
        return 0
    # Bounded search backwards only. Never lose the measured contact.
    return min(range(start - round(rate * .001), start + 1), key=lambda i: abs(int(pcm[i])))


def file_contact(path, group):
    with wave.open(str(path), 'rb') as wav:
        if wav.getnchannels() != 1 or wav.getsampwidth() != 2:
            raise ValueError(path)
        rate = wav.getframerate()
        pcm = array.array("h", wav.readframes(round(rate * .110)))
        if sys.byteorder == "big":
            pcm.byteswap()
        return contact_frame(pcm, rate, group)
