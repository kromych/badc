
unroll_trip_17_stays_rolled.aarch64:	file format elf64-littleaarch64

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
               	mov	x1, #0x0                // =0
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x0, x1
               	str	x0, [x2, x0, lsl #3]
               	add	x0, x0, #0x1
               	cmp	w0, #0x11
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	mov	x2, #0x11               // =17
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	cmp	w2, #0x4
               	b.lt	<addr>
               	and	x0, x2, #0xfffffffffffffffe
               	lsl	x2, x0, #3
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x5, x4, x1
               	ldr	q1, [x5]
               	add	v0.2d, v0.2d, v1.2d
               	add	x1, x1, #0x10
               	cmp	x1, x2
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x1, v0.d[0]
               	cmp	w0, #0x11
               	b.ge	<addr>
               	ldr	x2, [x3, x0, lsl #3]
               	add	x1, x1, x2
               	add	x0, x0, #0x1
               	cmp	w0, #0x11
               	b.lt	<addr>
               	cmp	w0, #0x11
               	cset	x0, eq
               	cmp	x1, #0x88
               	csel	x0, x0, xzr, eq
               	cmp	w0, #0x0
               	cset	x0, eq
               	ret
