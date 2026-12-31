
ternary_middle_comma.aarch64:	file format elf64-littleaarch64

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

<rt>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	w0, [sp, #0x8]
               	ldrsw	x0, [sp, #0x8]
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x30]!
               	stp	x29, x30, [sp, #0x20]
               	add	x29, sp, #0x20
               	mov	x0, #0x2a               // =42
               	bl	<addr>
               	mov	x20, x0
               	cmp	w20, #0x80
               	b.hs	<addr>
               	and	x2, x20, #0xff
               	mov	x1, #0x1                // =1
               	cmp	w2, #0x2a
               	b.eq	<addr>
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	x0, [sp, #0x18]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	str	x0, [sp, #0x10]
               	mov	x0, #0x0                // =0
               	bl	<addr>
               	mov	x4, x0
               	cmp	w20, #0x0
               	b.le	<addr>
               	mov	x0, #0xc8               // =200
               	bl	<addr>
               	cmp	w0, #0x80
               	b.hs	<addr>
               	and	x2, x0, #0xff
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	mov	x0, #0x5                // =5
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #-0x1               // =-1
               	ldr	x2, [sp, #0x18]
               	ldr	x3, [sp, #0x10]
               	bl	<addr>
               	mov	x0, #0x4                // =4
               	ldp	x29, x30, [sp, #0x20]
               	ldr	x20, [sp], #0x30
               	ret
               	mov	x1, #0x63               // =99
               	mov	x2, #0x0                // =0
               	b	<addr>
