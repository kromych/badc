
large_aggregate_copy.aarch64:	file format elf64-littleaarch64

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

<check>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x330
               	mov	x0, #0x2320             // =8992
               	mov	x2, sp
               	mov	x1, #0x0                // =0
               	mov	x16, #0x100             // =256
               	movk	x16, #0x302, lsl #16
               	movk	x16, #0x504, lsl #32
               	movk	x16, #0x706, lsl #48
               	dup	v0.2d, x16
               	mov	x16, #0x908             // =2312
               	movk	x16, #0xb0a, lsl #16
               	movk	x16, #0xd0c, lsl #32
               	movk	x16, #0xf0e, lsl #48
               	fmov	d1, x16
               	mov	v0.d[1], v1.d[0]
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x7f
               	and	v3.16b, v0.16b, v2.16b
               	str	q3, [x2, x1]
               	add	v0.16b, v0.16b, v1.16b
               	add	x1, x1, #0x10
               	cmp	x1, x0
               	b.ne	<addr>
               	mov	x17, #0x2328            // =9000
               	cmp	w0, w17
               	b.ge	<addr>
               	mov	x1, sp
               	and	x2, x0, #0x7f
               	strb	w2, [x1, x0]
               	add	x0, x0, #0x1
               	mov	x17, #0x2328            // =9000
               	cmp	w0, w17
               	b.lt	<addr>
               	mov	x0, #0x4d2              // =1234
               	str	w0, [sp, #0x2328]
               	ldrb	w0, [sp]
               	add	x16, sp, #0x2, lsl #12  // =0x2000
               	ldrb	w1, [x16]
               	cbnz	w0, <addr>
               	cbz	w1, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x2, lsl #12   // =0x2000
               	add	sp, sp, #0x330
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x2, lsl #12   // =0x2000
               	add	sp, sp, #0x330
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	b	<addr>
