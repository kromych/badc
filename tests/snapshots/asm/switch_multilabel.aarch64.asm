
switch_multilabel.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<classify>:
               	sxtw	x0, w0
               	sub	x0, x0, #0x30
               	cmp	x0, #0x35
               	b.hs	<addr>
               	mov	x1, #0xf                // =15
               	lsr	x1, x1, x0
               	tbnz	w1, #0x0, <addr>
               	mov	x1, #0x1e000000000000   // =8444249301319680
               	lsr	x1, x1, x0
               	tbnz	w1, #0x0, <addr>
               	mov	x1, #0x60000            // =393216
               	lsr	x0, x1, x0
               	tbnz	w0, #0x0, <addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x2                // =2
               	ret
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x3                // =3
               	ret

<main>:
               	mov	x0, #0x0                // =0
               	ret
