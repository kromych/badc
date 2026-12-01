
divmod_pair_shared_quotient.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	mov	x2, #0x0                // =0
               	adrp	x6, <addr>
               	add	x6, x6, <lo12>
               	mov	x1, x2
               	add	x0, x6, x1, lsl #4
               	ldrsw	x3, [x0]
               	ldrsw	x4, [x0, #0x4]
               	ldrsw	x5, [x0, #0x8]
               	ldrsw	x8, [x0, #0xc]
               	sdiv	w0, w3, w4
               	cmp	w0, w5
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	cbz	x0, <addr>
               	b	<addr>
               	mul	x7, x0, x4
               	sub	x4, x3, x7
               	cmp	w4, w8
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	b	<addr>
               	add	x0, x0, x4
               	add	x5, x5, x8
               	cmp	w0, w5
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	b	<addr>
               	cmp	w0, w5
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	b	<addr>
               	add	x0, x7, x4
               	cmp	w0, w3
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	b	<addr>
               	mov	x0, x2
               	add	x1, x1, #0x1
               	cmp	w1, #0xc
               	b.lo	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	add	x1, x1, #0x1
               	str	w1, [x0, #0x20]
               	mov	x0, x1
               	cmp	w0, #0x1
               	b.eq	<addr>
               	mov	x0, #0x34               // =52
               	ret
               	mov	x0, #0x24a0             // =9376
               	mov	x3, #0xa                // =10
               	mov	x4, #0x999a             // =39322
               	movk	x4, #0x1999, lsl #16
               	mov	x1, #0x0                // =0
               	mul	x2, x0, x4
               	lsr	x2, x2, #32
               	mul	x5, x2, x3
               	sub	x0, x0, x5
               	add	x1, x1, x0
               	mov	x0, x2
               	cmp	w0, #0x0
               	b.gt	<addr>
               	cmp	w1, #0x19
               	b.eq	<addr>
               	mov	x0, #0x35               // =53
               	ret
               	mov	x0, #0x0                // =0
               	ret
               	add	x0, x0, #0xa
               	ret
