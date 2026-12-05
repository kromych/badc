
qsort_and_bsearch_call_the_comparison_back.aarch64:	file format elf64-littleaarch64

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

<by_key>:
               	adrp	x2, <page>
               	ldrsw	x3, [x2, #0x50]
               	add	x3, x3, #0x1
               	str	w3, [x2, #0x50]
               	ldrsw	x0, [x0]
               	ldrsw	x1, [x1]
               	cmp	w0, w1
               	cset	x2, gt
               	cmp	w0, w1
               	cset	x0, lt
               	sub	x0, x2, x0
               	ret

<ints>:
               	ldrsw	x0, [x0]
               	ldrsw	x1, [x1]
               	sub	x0, x0, x1
               	ret

<names>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	ldr	x0, [x0]
               	ldr	x1, [x1]
               	bl	<addr>
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x210
               	stp	x20, x21, [sp]
               	str	x22, [sp, #0x10]
               	sub	x0, x29, #0x1a0
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	adrp	x22, <page>
               	add	x22, x22, <lo12>
               	mov	x3, x22
               	mov	x1, #0xc                // =12
               	mov	x2, #0x4                // =4
               	bl	<addr>
               	ldrsw	x1, [sp, #0x70]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x74]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x78]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x7c]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x80]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x84]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x88]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x8c]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x90]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x94]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x98]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x1, [sp, #0x9c]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sub	x0, x29, #0x1c8
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldr	x16, [x1, #0x20]
               	str	x16, [x0, #0x20]
               	mov	x1, #0x5                // =5
               	mov	x2, #0x8                // =8
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	ldr	x1, [sp, #0x48]
               	ldr	x2, [sp, #0x50]
               	ldr	x3, [sp, #0x58]
               	ldr	x4, [sp, #0x60]
               	ldr	x5, [sp, #0x68]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x4, #0x7                // =7
               	mov	x0, #0x0                // =0
               	mov	x1, #0x3039             // =12345
               	mov	x2, #0x4e6d             // =20077
               	movk	x2, #0x41c6, lsl #16
               	sub	x3, x29, #0x140
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	add	x5, x3, x0, lsl #3
               	mov	w6, w4
               	ubfx	x6, x6, #16, #2
               	str	w6, [x5]
               	str	w0, [x5, #0x4]
               	add	x5, x0, #0x1
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	add	x6, x3, x5, lsl #3
               	mov	w7, w4
               	ubfx	x7, x7, #16, #2
               	str	w7, [x6]
               	str	w5, [x6, #0x4]
               	add	x5, x0, #0x2
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	add	x6, x3, x5, lsl #3
               	mov	w7, w4
               	ubfx	x7, x7, #16, #2
               	str	w7, [x6]
               	str	w5, [x6, #0x4]
               	add	x5, x0, #0x3
               	mul	x4, x4, x2
               	add	x4, x4, x1
               	add	x6, x3, x5, lsl #3
               	mov	w7, w4
               	ubfx	x7, x7, #16, #2
               	str	w7, [x6]
               	str	w5, [x6, #0x4]
               	add	x0, x0, #0x4
               	cmp	w0, #0x28
               	b.lt	<addr>
               	sub	x21, x29, #0x140
               	mov	x0, x21
               	mov	x1, #0x28               // =40
               	mov	x2, #0x8                // =8
               	adrp	x3, <page>
               	add	x3, x3, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	mov	x1, x0
               	sub	x2, x0, #0x1
               	add	x2, x21, x2, lsl #3
               	ldrsw	x2, [x2]
               	add	x3, x21, x0, lsl #3
               	ldrsw	x3, [x3]
               	cmp	w2, w3
               	cset	x2, le
               	and	x1, x1, x2
               	add	x0, x0, #0x1
               	cmp	w0, #0x28
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x50]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x20, #0x0               // =0
               	add	x0, x21, x20, lsl #3
               	ldrsw	x1, [x0, #0x4]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	add	x20, x20, #0x1
               	cmp	w20, #0x28
               	b.lt	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	sub	x20, x29, #0x170
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x20]
               	ldp	x16, x17, [x0, #0x10]
               	stp	x16, x17, [x20, #0x10]
               	ldr	x16, [x0, #0x20]
               	str	x16, [x20, #0x20]
               	ldr	w16, [x0, #0x28]
               	str	w16, [x20, #0x28]
               	str	wzr, [sp, #0x40]
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	ldrsw	x0, [sp, #0x40]
               	add	x0, x0, #0x1
               	str	w0, [sp, #0x40]
               	ldrsw	x0, [sp, #0x40]
               	cmp	w0, #0x9
               	b.gt	<addr>
               	mov	x1, x20
               	mov	x4, x22
               	sub	x0, x29, #0x1d0
               	mov	x2, #0xb                // =11
               	mov	x3, #0x4                // =4
               	bl	<addr>
               	ldrsw	x1, [sp, #0x40]
               	cbz	x0, <addr>
               	sub	x0, x0, x20
               	asr	x2, x0, #63
               	add	x0, x0, x2, lsr #62
               	asr	x2, x0, #2
               	b	<addr>
               	mov	x2, #-0x1               // =-1
               	b	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	str	x0, [sp, #0x20]
               	sub	x0, x29, #0x1f0
               	sub	x1, x29, #0x1c8
               	mov	x2, #0x5                // =5
               	mov	x3, #0x8                // =8
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	bl	<addr>
               	mov	x20, x0
               	sub	x1, x29, #0x1e0
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldp	x16, x17, [x0]
               	stp	x16, x17, [x1]
               	ldr	x16, [x0, #0x10]
               	str	x16, [x1, #0x10]
               	mov	x0, #0x7                // =7
               	str	w0, [sp, #0x28]
               	sub	x0, x29, #0x1e8
               	mov	x2, #0x6                // =6
               	mov	x3, #0x4                // =4
               	adrp	x4, <page>
               	add	x4, x4, <lo12>
               	bl	<addr>
               	cbz	x20, <addr>
               	ldr	x1, [x20]
               	sub	x2, x29, #0x1e0
               	sub	x0, x0, x2
               	asr	x2, x0, #63
               	add	x0, x0, x2, lsr #62
               	asr	x2, x0, #2
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldr	x22, [sp, #0x10]
               	ldp	x20, x21, [sp]
               	add	sp, sp, #0x210
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	b	<addr>
