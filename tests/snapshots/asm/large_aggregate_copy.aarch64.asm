
large_aggregate_copy.aarch64:	file format elf64-littleaarch64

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

<check>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x330
               	mov	x0, #0x0                // =0
               	mov	x2, #0x2328             // =9000
               	mov	x3, sp
               	cmp	w2, #0x20
               	b.lt	<addr>
               	and	x0, x2, #0xfffffffffffffff0
               	mov	x4, sp
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	mov	x5, #0x1                // =1
               	mov	v0.b[1], w5
               	mov	x5, #0x2                // =2
               	mov	v0.b[2], w5
               	mov	x5, #0x3                // =3
               	mov	v0.b[3], w5
               	mov	x5, #0x4                // =4
               	mov	v0.b[4], w5
               	mov	x5, #0x5                // =5
               	mov	v0.b[5], w5
               	mov	x5, #0x6                // =6
               	mov	v0.b[6], w5
               	mov	x5, #0x7                // =7
               	mov	v0.b[7], w5
               	mov	x5, #0x8                // =8
               	mov	v0.b[8], w5
               	mov	x5, #0x9                // =9
               	mov	v0.b[9], w5
               	mov	x5, #0xa                // =10
               	mov	v0.b[10], w5
               	mov	x5, #0xb                // =11
               	mov	v0.b[11], w5
               	mov	x5, #0xc                // =12
               	mov	v0.b[12], w5
               	mov	x5, #0xd                // =13
               	mov	v0.b[13], w5
               	mov	x5, #0xe                // =14
               	mov	v0.b[14], w5
               	mov	x5, #0xf                // =15
               	mov	v0.b[15], w5
               	movi	v1.16b, #0x10
               	movi	v2.16b, #0x7f
               	and	v3.16b, v0.16b, v2.16b
               	add	x5, x4, x1
               	str	q3, [x5]
               	add	v0.16b, v0.16b, v1.16b
               	add	x1, x1, #0x10
               	cmp	x1, x0
               	b.ne	<addr>
               	cmp	w0, w2
               	b.ge	<addr>
               	and	x1, x0, #0x7f
               	strb	w1, [x3, x0]
               	add	x0, x0, #0x1
               	cmp	w0, w2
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
