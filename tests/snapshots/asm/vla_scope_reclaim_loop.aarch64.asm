
vla_scope_reclaim_loop.aarch64:	file format elf64-littleaarch64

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
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x4, #0x0                // =0
               	mov	x6, #0x86a0             // =34464
               	movk	x6, #0x1, lsl #16
               	mov	x7, #0x2                // =2
               	movk	x7, #0x3, lsl #32
               	mov	x16, #0x100000000       // =4294967296
               	dup	v2.2d, x16
               	movi	v1.4s, #0x4
               	mov	x5, x4
               	mov	x8, sp
               	mov	x0, #0x100              // =256
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x1, sp
               	sub	x1, x1, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x1
               	mov	x2, #0x100              // =256
               	mov	x0, #0x0                // =0
               	mov	v0.16b, v2.16b
               	mov	v0.d[1], x7
               	add	x3, x1, x0
               	str	q0, [x3]
               	add	v0.4s, v0.4s, v1.4s
               	add	x0, x0, #0x10
               	cmp	x0, x2
               	b.ne	<addr>
               	and	x0, x4, #0x3f
               	ldrsw	x0, [x1, x0, lsl #2]
               	add	x5, x5, x0
               	mov	sp, x8
               	add	x4, x4, #0x1
               	cmp	w4, w6
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	mov	x1, #0x86a0             // =34464
               	movk	x1, #0x1, lsl #16
               	movi	v0.2d, #0000000000000000
               	mov	x2, #0x1                // =1
               	mov	v0.d[1], x2
               	mov	x16, #0x2               // =2
               	dup	v2.2d, x16
               	mov	x16, #0x3f              // =63
               	dup	v3.2d, x16
               	movi	v1.2d, #0000000000000000
               	and	v4.16b, v0.16b, v3.16b
               	add	v1.2d, v1.2d, v4.2d
               	add	v0.2d, v0.2d, v2.2d
               	add	x0, x0, #0x2
               	cmp	x0, x1
               	b.ne	<addr>
               	ext	v0.16b, v1.16b, v1.16b, #0x8
               	add	v0.2d, v1.2d, v0.2d
               	mov	x0, v0.d[0]
               	cmp	x5, x0
               	mov	x17, #0x1               // =1
               	csel	x0, xzr, x17, eq
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
