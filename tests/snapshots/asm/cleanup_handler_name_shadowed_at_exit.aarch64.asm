
cleanup_handler_name_shadowed_at_exit.aarch64:	file format elf64-littleaarch64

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

<cl>:
               	adrp	x1, <page>
               	ldrsw	x2, [x1, #0x20]
               	ldrsw	x0, [x0]
               	add	x0, x2, x0
               	str	w0, [x1, #0x20]
               	ret

<on_return>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x7                // =7
               	str	w0, [sp, #0x8]
               	add	x0, sp, #0x8
               	bl	<addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<on_break>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	str	wzr, [sp, #0x8]
               	add	x0, sp, #0x8
               	bl	<addr>
               	mov	x0, #0x1                // =1
               	str	w0, [sp, #0x8]
               	add	x0, sp, #0x8
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	str	w0, [sp, #0x8]
               	add	x0, sp, #0x8
               	bl	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<at_function_end>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x10
               	mov	x0, #0x64               // =100
               	str	w0, [sp, #0x8]
               	add	x0, sp, #0x8
               	bl	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x10
               	ldp	x29, x30, [sp], #0x10
               	ret

<main>:
               	str	x20, [sp, #-0x20]!
               	stp	x29, x30, [sp, #0x10]
               	add	x29, sp, #0x10
               	adrp	x0, <page>
               	str	wzr, [x0, #0x20]
               	mov	x0, #0x1                // =1
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	cmp	w1, #0x7
               	cset	x1, ne
               	mov	x2, #0x0                // =0
               	orr	x20, x2, x1
               	str	wzr, [x0, #0x20]
               	mov	x0, #0x5                // =5
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x1, [x0, #0x20]
               	cmp	w1, #0x3
               	cset	x1, ne
               	orr	x20, x20, x1, lsl #1
               	str	wzr, [x0, #0x20]
               	bl	<addr>
               	adrp	x0, <page>
               	ldrsw	x0, [x0, #0x20]
               	cmp	w0, #0x64
               	cset	x0, ne
               	orr	x0, x20, x0, lsl #2
               	cmp	w0, #0x0
               	cset	x0, ne
               	ldp	x29, x30, [sp, #0x10]
               	ldr	x20, [sp], #0x20
               	ret
