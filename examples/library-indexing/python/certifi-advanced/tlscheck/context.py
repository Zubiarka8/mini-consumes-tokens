import os
import ssl

import certifi
from certifi import contents, where

from tlscheck.bundle import count_certificates, pick_cafile


def bundle_path():
    return pick_cafile(os.environ, where())


def make_context():
    context = ssl.create_default_context(cafile=bundle_path())
    context.minimum_version = ssl.TLSVersion.TLSv1_2
    return context


def bundle_size():
    return count_certificates(contents())


def bundle_info():
    return {"path": certifi.where(), "certificates": bundle_size()}
