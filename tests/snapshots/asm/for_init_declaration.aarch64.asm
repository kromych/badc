
for_init_declaration.aarch64:	file format elf64-littleaarch64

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
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x0, #0x1                // =1
               	movk	x0, #0x2, lsl #32
               	mov	x3, #0x4                // =4
               	str	x0, [x2]
               	str	w3, [x2, #0x8]
               	mov	x0, #0x0                // =0
               	add	x3, x2, #0xc
               	sub	x4, x3, x2
               	cmp	x2, x3
               	csel	x3, x4, xzr, ls
               	lsr	x3, x3, #2
               	add	x5, x2, #0xc
               	cmp	x3, #0x8
               	b.lo	<addr>
               	and	x0, x3, #0xfffffffffffffffc
               	lsl	x3, x0, #2
               	mov	x1, #0x0                // =0
               	movi	v0.2d, #0000000000000000
               	ldr	q1, [x2, x1]
               	add	v0.4s, v0.4s, v1.4s
               	add	x1, x1, #0x10
               	cmp	x1, x3
               	b.ne	<addr>
               	addv	s0, v0.4s
               	smov	x1, v0.s[0]
               	add	x3, x2, x0, lsl #2
               	cmp	x3, x5
               	b.hs	<addr>
               	ldrsw	x3, [x3]
               	add	x1, x1, x3
               	add	x0, x0, #0x1
               	add	x3, x2, x0, lsl #2
               	cmp	x3, x5
               	b.lo	<addr>
               	cmp	w1, #0x7
               	b.eq	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x0                // =0
               	mov	x2, #0x1                // =1
               	movk	x2, #0x2, lsl #32
               	mov	x3, #0x4                // =4
               	str	x2, [x0]
               	add	x2, x0, #0xc
               	str	w3, [x0, #0x8]
               	cmp	x0, x2
               	b.hs	<addr>
               	ldrsw	x3, [x0]
               	add	x1, x1, x3
               	add	x0, x0, #0x4
               	cmp	x0, x2
               	b.lo	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
