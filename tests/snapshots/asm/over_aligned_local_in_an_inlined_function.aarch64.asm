
over_aligned_local_in_an_inlined_function.aarch64:	file format elf64-littleaarch64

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
               	sub	sp, sp, #0x40
               	mov	x16, sp
               	and	sp, x16, #0xffffffffffffffc0
               	add	x1, sp, #0x20
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	mov	x2, sp
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp]
               	mov	x0, #0x2                // =2
               	mov	x3, #0x2                // =2
               	movk	x3, #0x3, lsl #32
               	str	x3, [sp, #0x8]
               	mov	x3, #0x4                // =4
               	movk	x3, #0x5, lsl #32
               	str	x3, [sp, #0x10]
               	mov	x3, #0x6                // =6
               	movk	x3, #0x7, lsl #32
               	str	x3, [sp, #0x18]
               	tst	x2, #0x1f
               	mov	x16, #0x3e8             // =1000
               	csel	x2, x16, xzr, ne
               	ldrsw	x3, [sp, #0x4]
               	add	x2, x2, x3
               	ldrsw	x3, [sp, #0x8]
               	add	x2, x2, x3
               	ldrsw	x3, [sp, #0xc]
               	add	x2, x2, x3
               	ldrsw	x3, [sp, #0x10]
               	add	x2, x2, x3
               	ldrsw	x3, [sp, #0x14]
               	add	x2, x2, x3
               	ldrsw	x3, [sp, #0x18]
               	add	x2, x2, x3
               	ldrsw	x3, [sp, #0x1c]
               	add	x2, x2, x3
               	mov	x3, sp
               	mov	x4, #0x100              // =256
               	strh	w4, [sp]
               	strb	w0, [sp, #0x2]
               	tst	x3, #0x3f
               	mov	x16, #0x3e8             // =1000
               	csel	x3, x16, xzr, ne
               	ldrb	w4, [sp, #0x1]
               	add	x3, x3, x4
               	ldrb	w4, [sp, #0x2]
               	add	x3, x3, x4
               	add	x2, x2, x3
               	mov	x3, sp
               	mov	x4, #0x1                // =1
               	movk	x4, #0x2, lsl #32
               	str	x4, [sp]
               	mov	x4, #0x3                // =3
               	movk	x4, #0x4, lsl #32
               	str	x4, [sp, #0x8]
               	mov	x4, #0x5                // =5
               	movk	x4, #0x6, lsl #32
               	str	x4, [sp, #0x10]
               	mov	x4, #0x7                // =7
               	movk	x4, #0x8, lsl #32
               	str	x4, [sp, #0x18]
               	tst	x3, #0x1f
               	mov	x16, #0x3e8             // =1000
               	csel	x3, x16, xzr, ne
               	ldrsw	x4, [sp]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x4]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x8]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0xc]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x10]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x14]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x18]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x1c]
               	add	x3, x3, x4
               	mov	x4, sp
               	mov	x5, #0x101              // =257
               	strh	w5, [sp]
               	strb	w0, [sp, #0x2]
               	tst	x4, #0x3f
               	mov	x16, #0x3e8             // =1000
               	csel	x4, x16, xzr, ne
               	ldrb	w5, [sp]
               	add	x4, x4, x5
               	ldrb	w5, [sp, #0x1]
               	add	x4, x4, x5
               	ldrb	w5, [sp, #0x2]
               	add	x4, x4, x5
               	add	x3, x3, x4
               	add	x2, x2, x3
               	mov	x3, sp
               	mov	x4, #0x2                // =2
               	movk	x4, #0x3, lsl #32
               	str	x4, [sp]
               	mov	x4, #0x4                // =4
               	movk	x4, #0x5, lsl #32
               	str	x4, [sp, #0x8]
               	mov	x4, #0x6                // =6
               	movk	x4, #0x7, lsl #32
               	str	x4, [sp, #0x10]
               	mov	x4, #0x8                // =8
               	movk	x4, #0x9, lsl #32
               	str	x4, [sp, #0x18]
               	tst	x3, #0x1f
               	mov	x16, #0x3e8             // =1000
               	csel	x3, x16, xzr, ne
               	ldrsw	x4, [sp]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x4]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x8]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0xc]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x10]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x14]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x18]
               	add	x3, x3, x4
               	ldrsw	x4, [sp, #0x1c]
               	add	x3, x3, x4
               	mov	x4, sp
               	mov	x5, #0x102              // =258
               	strh	w5, [sp]
               	strb	w0, [sp, #0x2]
               	tst	x4, #0x3f
               	mov	x16, #0x3e8             // =1000
               	csel	x0, x16, xzr, ne
               	ldrb	w4, [sp]
               	add	x0, x0, x4
               	ldrb	w4, [sp, #0x1]
               	add	x0, x0, x4
               	ldrb	w4, [sp, #0x2]
               	add	x0, x0, x4
               	add	x0, x3, x0
               	add	x0, x2, x0
               	cmp	w0, #0x78
               	b.ne	<addr>
               	and	x0, x1, #0xf
               	cbnz	w0, <addr>
               	mov	x0, #0x0                // =0
               	mov	sp, x29
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	b	<addr>
