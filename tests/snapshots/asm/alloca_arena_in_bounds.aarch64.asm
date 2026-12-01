
alloca_arena_in_bounds.aarch64:	file format elf64-littleaarch64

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
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x2, #0x1f40             // =8000
               	add	x17, x2, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x20, sp
               	sub	x20, x20, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x20
               	mov	x0, x20
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	mov	x1, #0x1f40             // =8000
               	mov	x0, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	add	x2, x20, x0
               	ldr	q1, [x2]
               	uaddlp	v1.8h, v1.16b
               	uaddlp	v1.4s, v1.8h
               	uadalp	v0.2d, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, x1
               	b.ne	<addr>
               	ext	v1.16b, v0.16b, v0.16b, #0x8
               	add	v0.2d, v0.2d, v1.2d
               	mov	x0, v0.d[0]
               	mov	x17, #0x5dc0            // =24000
               	cmp	w0, w17
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	sub	sp, x29, #0x20
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
