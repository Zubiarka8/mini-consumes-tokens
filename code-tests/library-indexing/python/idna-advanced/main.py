import sys

from hosts.convert import codec_round_trip, label_forms
from hosts.normalize import display_host, safe_hosts

if __name__ == "__main__":
    print(safe_hosts(sys.argv[1:]))
    print(display_host("https://xn--knigsgchen-b4a3dun.example"))
    print(label_forms("测试"), codec_round_trip("домен.испытание"))
