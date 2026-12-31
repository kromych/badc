
static_over_alignment.aarch64:	file format elf64-littleaarch64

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
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x0, #0x3                // =3
               	str	w0, [x1]
               	and	x1, x1, #0x3f
               	cbz	w1, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	adrp	x1, <addr>
               	add	x1, x1, <lo12>
               	mov	x2, #0x9                // =9
               	strb	w2, [x1]
               	and	x1, x1, #0xfff
               	cbz	w1, <addr>
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	and	x1, x0, #0x3f
               	cbz	w1, <addr>
               	mov	x0, #0x5                // =5
               	ret
               	ldrsw	x0, [x0]
               	cmp	w0, #0xb
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	ret
               	adrp	x0, <addr>
               	add	x0, x0, <lo12>
               	and	x1, x0, #0x7f
               	cbz	w1, <addr>
               	mov	x0, #0x7                // =7
               	ret
               	ldr	x0, [x0]
               	cmp	w0, #0x7
               	b.ne	<addr>
               	mov	x0, #0x0                // =0
               	ret
