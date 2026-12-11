"""`--mode probe`: report the interpreter, torch and the GPU backends."""

import platform

from . import __version__, protocol


def run(send):
    import torch  # imported here: probe is the only mode that needs it in stage 1

    mps = bool(torch.backends.mps.is_available())
    cuda = bool(torch.cuda.is_available())
    send(protocol.ready(__version__, torch.__version__.split("+")[0], mps, cuda,
                        platform.python_version()))
    send(protocol.done())
    return 0
