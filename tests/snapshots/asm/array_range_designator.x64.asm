
array_range_designator.x64:	file format elf64-x86-64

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

<dispatch>:
               	movslq	%edi, %rdi
               	leaq	<rip>, %rax # <addr>
               	jmpq	*(%rax,%rdi,8)
               	movl	$0x64, %eax
               	retq
               	movl	$0xc8, %eax
               	retq
               	movl	$0x3e7, %eax            # imm = 0x3E7
               	retq

<main>:
               	pushq	%rax
               	xorl	%edi, %edi
               	callq	<addr>
               	cmpl	$0x64, %eax
               	je	<addr>
               	movl	$0xa, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	callq	<addr>
               	cmpl	$0xc8, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	movl	$0x2, %edi
               	callq	<addr>
               	cmpl	$0x3e7, %eax            # imm = 0x3E7
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	movl	$0x5, %edi
               	callq	<addr>
               	cmpl	$0x3e7, %eax            # imm = 0x3E7
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%r11
               	retq
               	movl	$0x7, %edi
               	callq	<addr>
               	cmpl	$0x3e7, %eax            # imm = 0x3E7
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
