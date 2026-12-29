
int128_return_scalar.aarch64:	file format elf64-littleaarch64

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
               	ldr	x0, [x0, <lo12>]
               	asr	x1, x0, #63
               	eor	x2, x0, #0xfffffffffffffffd
               	orn	x1, x2, x1
               	cbz	x1, <addr>
               	mov	x0, #0x2                // =2
               	ret
               	asr	x1, x0, #63
               	asr	x2, x1, #63
               	mvn	x1, x1
               	orn	x1, x1, x2
               	cbz	w1, <addr>
               	mov	x0, #0x3                // =3
               	ret
               	adrp	x1, <page>
               	ldr	x1, [x1, <lo12>]
               	mvn	x1, x1
               	cbz	x1, <addr>
               	mov	x0, #0x4                // =4
               	ret
               	asr	x1, x0, #63
               	eor	x2, x0, #0xfffffffffffffffd
               	orn	x1, x2, x1
               	cbz	w1, <addr>
               	mov	x0, #0x6                // =6
               	ret
               	add	x0, x0, #0x4
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	ret
               	mov	x0, #0x0                // =0
               	ret
