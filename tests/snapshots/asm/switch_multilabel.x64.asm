
switch_multilabel.x64:	file format elf64-x86-64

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

<classify>:
               	movslq	%edi, %rdi
               	leaq	-0x30(%rdi), %rax
               	cmpq	$0x35, %rax
               	jae	<addr>
               	movl	$0xf, %ecx
               	shrxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	movabsq	$0x1e000000000000, %rcx # imm = 0x1E000000000000
               	shrxq	%rax, %rcx, %rcx
               	testb	$0x1, %cl
               	jne	<addr>
               	movl	$0x60000, %ecx          # imm = 0x60000
               	shrxq	%rax, %rcx, %rax
               	testb	$0x1, %al
               	jne	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x2, %eax
               	retq
               	movl	$0x1, %eax
               	retq
               	movl	$0x3, %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
