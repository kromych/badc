
arrays_basic.aarch64:	file format elf64-littleaarch64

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

<main>:
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0xa00000000        // =42949672960
               	str	x1, [x0]
               	mov	x1, #0x14               // =20
               	movk	x1, #0x1e, lsl #32
               	str	x1, [x0, #0x8]
               	mov	x1, #0x28               // =40
               	str	w1, [x0, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x6968             // =26984
               	strh	w1, [x0]
               	strb	wzr, [x0, #0x2]
               	mov	x0, #0x0                // =0
               	ret
