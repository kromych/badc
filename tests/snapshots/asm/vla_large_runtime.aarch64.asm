
vla_large_runtime.aarch64:	file format elf64-littleaarch64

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
               	mov	x4, #0x1                // =1
               	stur	w4, [x29, #-0x10]
               	ldursw	x0, [x29, #-0x10]
               	lsl	x3, x0, #18
               	lsl	x0, x3, #2
               	add	x17, x0, #0xf
               	and	x17, x17, #0xfffffffffffffff0
               	mov	x2, sp
               	sub	x2, x2, x17
               	lsr	x17, x17, #12
               	cbz	x17, <addr>
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	subs	x17, x17, #0x1
               	b.ne	<addr>
               	mov	sp, x2
               	mov	x0, #0x0                // =0
               	cmp	x3, #0x8
               	b.lt	<addr>
               	and	x0, x3, #0xfffffffffffffffc
               	lsl	x5, x0, #2
               	mov	x1, #0x0                // =0
               	movi	v0.4s, #0x1
               	add	x6, x2, x1
               	str	q0, [x6]
               	add	x1, x1, #0x10
               	cmp	x1, x5
               	b.ne	<addr>
               	cmp	x0, x3
               	b.ge	<addr>
               	str	w4, [x2, x0, lsl #2]
               	add	x0, x0, #0x1
               	cmp	x0, x3
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	mov	x1, x0
               	cmp	x0, x3
               	b.ge	<addr>
               	ldrsw	x4, [x2, x0, lsl #2]
               	add	x1, x1, x4
               	add	x0, x0, #0x1
               	cmp	x0, x3
               	b.lt	<addr>
               	cmp	x1, x3
               	mov	x16, #0x2a              // =42
               	mov	x17, #0x1               // =1
               	csel	x0, x16, x17, eq
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
