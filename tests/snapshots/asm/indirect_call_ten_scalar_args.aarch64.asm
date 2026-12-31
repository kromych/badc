
indirect_call_ten_scalar_args.aarch64:	file format elf64-littleaarch64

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
               	adrp	x0, <page>
               	ldr	x0, [x0, <lo12>]
               	add	x1, x0, #0x1
               	add	x2, x0, #0x2
               	add	x3, x0, #0x3
               	add	x4, x0, #0x4
               	add	x5, x0, #0x5
               	add	x6, x0, #0x6
               	add	x7, x0, #0x7
               	add	x8, x0, #0x8
               	add	x9, x0, #0x9
               	add	x0, x0, x1, lsl #1
               	add	x1, x2, x2, lsl #1
               	add	x0, x0, x1
               	add	x0, x0, x3, lsl #2
               	add	x1, x4, x4, lsl #2
               	add	x0, x0, x1
               	mov	x1, #0x6                // =6
               	madd	x0, x5, x1, x0
               	mov	x1, #0x7                // =7
               	madd	x0, x6, x1, x0
               	add	x0, x0, x7, lsl #3
               	add	x1, x8, x8, lsl #3
               	add	x0, x0, x1
               	mov	x1, #0xa                // =10
               	madd	x0, x9, x1, x0
               	cmp	x0, #0x181
               	b.eq	<addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret
