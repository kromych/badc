
for_init_decl_in_loop.x64:	file format elf64-x86-64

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

<run>:
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	imull	$0x64, %edx, %ecx
               	addl	%ecx, %eax
               	leal	0x1(%rcx), %esi
               	addl	%esi, %eax
               	leal	0x2(%rcx), %esi
               	addl	%esi, %eax
               	leal	0x3(%rcx), %esi
               	addl	%esi, %eax
               	leal	0x4(%rcx), %esi
               	addl	%esi, %eax
               	leal	0x5(%rcx), %esi
               	addl	%esi, %eax
               	leal	0x6(%rcx), %esi
               	addl	%esi, %eax
               	leal	0x7(%rcx), %esi
               	addl	%esi, %eax
               	leal	0x8(%rcx), %esi
               	addl	%esi, %eax
               	leal	0x9(%rcx), %esi
               	addl	%esi, %eax
               	addl	$0xa, %ecx
               	addl	%eax, %ecx
               	imull	$0x64, %edx, %eax
               	leal	0xb(%rax), %esi
               	addl	%esi, %ecx
               	leal	0xc(%rax), %esi
               	addl	%esi, %ecx
               	leal	0xd(%rax), %esi
               	addl	%esi, %ecx
               	leal	0xe(%rax), %esi
               	addl	%esi, %ecx
               	addl	$0xf, %eax
               	addl	%ecx, %eax
               	incl	%edx
               	nopl	(%rax)
               	cmpl	$0x5, %edx
               	jl	<addr>
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
