
inline_asm_rw_aggregate_param.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x1, sp
               	mov	x0, #0x100              // =256
               	strh	w0, [sp]
               	mov	x0, #0x302              // =770
               	strh	w0, [sp, #0x2]
               	mov	x0, #0x504              // =1284
               	strh	w0, [sp, #0x4]
               	mov	x0, #0x706              // =1798
               	strh	w0, [sp, #0x6]
               	mov	x0, #0x908              // =2312
               	strh	w0, [sp, #0x8]
               	mov	x0, #0xb0a              // =2826
               	strh	w0, [sp, #0xa]
               	mov	x0, #0xd0c              // =3340
               	strh	w0, [sp, #0xc]
               	mov	x0, #0xf0e              // =3854
               	strh	w0, [sp, #0xe]
               	movi	v0.16b, #0xa
               	add	x2, sp, #0x10
               	ldr	q1, [sp]
               	add	v1.16b, v1.16b, v0.16b
               	str	q1, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x2, x0]
               	add	x4, x0, #0xa
               	cmp	w3, w4
               	b.ne	<addr>
               	ldrb	w3, [x1, x0]
               	cmp	w3, w0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x10
               	mov	x2, sp
               	ldr	q1, [sp]
               	add	v1.16b, v1.16b, v0.16b
               	str	q1, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	add	x4, x0, #0xa
               	cmp	w3, w4
               	b.ne	<addr>
               	ldrb	w3, [x2, x0]
               	cmp	w3, w0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	add	x1, sp, #0x10
               	mov	x2, sp
               	ldr	q1, [sp]
               	add	v1.16b, v1.16b, v0.16b
               	mov	v16.16b, v1.16b
               	add	v16.16b, v16.16b, v0.16b
               	mov	v0.16b, v16.16b
               	str	q0, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	ldrb	w3, [x1, x0]
               	add	x4, x0, #0x14
               	cmp	w3, w4
               	b.ne	<addr>
               	ldrb	w3, [x2, x0]
               	cmp	w3, w0
               	b.ne	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x10
               	b.lt	<addr>
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
