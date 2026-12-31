
mul_add_contraction.aarch64:	file format elf64-littleaarch64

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
               	mov	x1, #0x0                // =0
               	mov	x6, #0x18               // =24
               	adrp	x7, <addr>
               	add	x7, x7, <lo12>
               	madd	x0, x1, x6, x7
               	ldpsw	x2, x4, [x0]
               	ldrsw	x3, [x0, #0x8]
               	mul	x2, x2, x4
               	add	x4, x3, x2
               	ldrsw	x5, [x0, #0xc]
               	cmp	w4, w5
               	b.ne	<addr>
               	cmp	w4, w5
               	b.ne	<addr>
               	sub	x4, x3, x2
               	ldrsw	x5, [x0, #0x10]
               	cmp	w4, w5
               	b.ne	<addr>
               	sub	x3, x2, x3
               	ldrsw	x0, [x0, #0x14]
               	cmp	w3, w0
               	b.ne	<addr>
               	eor	x0, x4, x2
               	eor	x2, x5, x2
               	cmp	w0, w2
               	b.ne	<addr>
               	cmp	w4, w5
               	b.ne	<addr>
               	add	x1, x1, #0x1
               	cmp	w1, #0x7
               	b.lo	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0xf                // =15
               	ret
               	mov	x0, #0xe                // =14
               	ret
               	mov	x0, #0xd                // =13
               	ret
               	mov	x0, #0xc                // =12
               	ret
               	mov	x0, #0xb                // =11
               	ret
               	mov	x0, #0xa                // =10
               	ret
