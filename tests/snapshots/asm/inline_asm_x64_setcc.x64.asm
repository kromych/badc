
inline_asm_x64_setcc.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	movl	$0x5, %r10d
               	movl	$0x5, %r11d
               	cmpq	%r11, %r10
               	sete	%al
               	andl	$0xff, %eax
               	imull	$0x14, %eax, %ecx
               	movl	$0x3, %r10d
               	movl	$0x7, %r11d
               	cmpq	%r11, %r10
               	setl	%al
               	andl	$0xff, %eax
               	imull	$0xf, %eax, %eax
               	addl	%eax, %ecx
               	movl	$0x9, %r10d
               	movl	$0x4, %r11d
               	cmpq	%r11, %r10
               	setg	%al
               	andl	$0xff, %eax
               	imull	$0x7, %eax, %eax
               	addl	%eax, %ecx
               	movl	$0x1, %r10d
               	movl	$0x2, %r11d
               	cmpq	%r11, %r10
               	sete	%al
               	andl	$0xff, %eax
               	imull	$0x64, %eax, %eax
               	addl	%eax, %ecx
               	movl	$0x9, %r10d
               	movl	$0x3, %r11d
               	cmpq	%r11, %r10
               	setl	%al
               	andl	$0xff, %eax
               	imull	$0x64, %eax, %eax
               	addl	%eax, %ecx
               	movl	$0x4, %r10d
               	movl	$0x9, %r11d
               	cmpq	%r11, %r10
               	setg	%al
               	andl	$0xff, %eax
               	imull	$0x64, %eax, %eax
               	addl	%ecx, %eax
               	retq
