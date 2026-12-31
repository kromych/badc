
functions_that_declarations_name_again.aarch64:	file format elf64-littleaarch64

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

<two_names_twice>:
               	lsl	x0, x0, #1
               	add	x0, x0, #0x1
               	ret

<two_names_low>:
               	cmp	w0, #0x10
               	mov	x16, #0x1               // =1
               	mov	x17, #0x2               // =2
               	csel	x0, x16, x17, lo
               	ret

<two_names_first>:
               	ldrsw	x0, [x0]
               	add	x0, x0, #0x1
               	ret

<two_names_lone>:
               	add	x0, x0, #0x5
               	ret

<two_names_once>:
               	sub	x0, x0, #0x5
               	ret

<two_names_held>:
               	add	x0, x0, x0, lsl #1
               	ret

<two_names_taken>:
               	add	x0, x0, x0, lsl #2
               	ret

<through>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	mov	x2, x0
               	mov	x9, x2
               	mov	x0, x1
               	ldp	x29, x30, [sp], #0x10
               	br	x9

<two_names_inner>:
               	lsl	x17, x0, #3
               	sub	x0, x17, x0
               	ret

<two_names_code>:
               	add	x0, x0, x0, lsl #3
               	ret

<two_names_soft>:
               	mov	x17, #0xb               // =11
               	mul	x0, x0, x17
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x0, #0x4                // =4
               	str	w0, [sp, #0x10]
               	mov	x0, #0x6                // =6
               	str	w0, [sp, #0x8]
               	ldrsw	x0, [sp, #0x10]
               	bl	<addr>
               	cmp	w0, #0x9
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x10]
               	and	x0, x0, #0x7
               	bl	<addr>
               	add	x0, x0, #0x1
               	cmp	w0, #0x2
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	add	x0, x0, x0, lsl #2
               	lsl	x0, x0, #1
               	bl	<addr>
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x8
               	bl	<addr>
               	cmp	w0, #0x7
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	str	w0, [sp, #0x18]
               	add	x0, sp, #0x18
               	bl	<addr>
               	cmp	w0, #0x5
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x10]
               	bl	<addr>
               	cmp	w0, #0x9
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	sub	x0, x0, #0x5
               	cmn	w0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x9                // =9
               	bl	<addr>
               	cmp	w0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	ldrsw	x1, [sp, #0x10]
               	sub	x1, x1, #0x4
               	ldr	x1, [x0, w1, sxtw #3]
               	ldrsw	x0, [sp, #0x10]
               	blr	x1
               	cmp	w0, #0xc
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x1, [sp, #0x10]
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	bl	<addr>
               	cmp	w0, #0x14
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldrsw	x0, [sp, #0x10]
               	bl	<addr>
               	cmp	w0, #0x1c
               	b.eq	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrsw	x0, [sp, #0x10]
               	blr	x1
               	cmp	w0, #0x24
               	b.eq	<addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	cbz	x0, <addr>
               	ldrsw	x0, [sp, #0x10]
               	bl	<addr>
               	cmp	w0, #0x2c
               	b.ne	<addr>
               	ldrsw	x0, [sp, #0x10]
               	add	x0, x0, #0x1
               	bl	<addr>
               	cmp	w0, #0x37
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
