
sieve_of_eratosthenes.aarch64:	file format elf64-littleaarch64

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
               	mov	x1, #0x2                // =2
               	mov	x2, #0x86a0             // =34464
               	movk	x2, #0x1, lsl #16
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	b	<addr>
               	add	x1, x1, #0x1
               	mul	x0, x1, x1
               	cmp	x0, x2
               	b.ge	<addr>
               	ldrb	w4, [x3, x1]
               	cbnz	w4, <addr>
               	cmp	w0, w2
               	b.ge	<addr>
               	mov	x4, #0x1                // =1
               	strb	w4, [x3, x0]
               	add	x0, x0, x1
               	cmp	w0, w2
               	b.lt	<addr>
               	b	<addr>
               	mov	x1, #0x0                // =0
               	mov	x0, #0x2                // =2
               	mov	x2, #0x86a0             // =34464
               	movk	x2, #0x1, lsl #16
               	cmp	w0, w2
               	cset	x4, lt
               	sub	x3, x2, x0
               	cmp	w3, #0x20
               	cset	x6, hs
               	adrp	x5, <page>
               	add	x5, x5, <lo12>
               	and	x4, x4, x6
               	cbz	x4, <addr>
               	and	x3, x3, #0xfffffffffffffff0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	add	x4, x1, x0
               	add	x0, x0, x3
               	mov	x1, #0x0                // =0
               	movi	v1.2d, #0000000000000000
               	movi	v2.16b, #0x1
               	movi	v0.2d, #0000000000000000
               	add	x6, x4, x1
               	ldr	q3, [x6]
               	cmeq	v3.16b, v3.16b, v1.16b
               	and	v3.16b, v3.16b, v2.16b
               	uaddlp	v3.8h, v3.16b
               	uaddlp	v3.4s, v3.8h
               	uadalp	v0.2d, v3.4s
               	add	x1, x1, #0x10
               	cmp	x1, x3
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x1, v0.d[0]
               	cmp	w0, w2
               	b.ge	<addr>
               	ldrb	w4, [x5, x0]
               	cmp	w4, #0x0
               	cinc	x1, x1, eq
               	add	x0, x0, #0x1
               	cmp	w0, w2
               	b.lt	<addr>
               	mov	x17, #0x2578            // =9592
               	cmp	w1, w17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	ret
