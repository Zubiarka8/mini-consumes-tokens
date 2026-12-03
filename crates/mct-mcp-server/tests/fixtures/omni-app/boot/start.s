; boot sequence
.include "defs.s"
main:
        call    setup
        ret
setup:
        ret
banner:
        .asciz "ok"
