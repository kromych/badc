
fn_ptr_ternary_call_return.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	add	x0, x0, <lo12>
               	mov	x1, #0x6789             // =26505
               	movk	x1, #0x2345, lsl #16
               	movk	x1, #0x1, lsl #32
               	mov	x2, #0x7891             // =30865
               	movk	x2, #0x3456, lsl #16
               	movk	x2, #0x12, lsl #32
               	bl	<addr>
               	mov	x0, #0x0                // =0
               	ldp	x29, x30, [sp], #0x10
               	ret
