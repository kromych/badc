
forward_enum_tag_redeclaration.x64:	file format elf64-x86-64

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

<get_subrequest>:
               	movq	%rdi, %rax
               	movl	(%rax), %ecx
               	andl	$0xff, %esi
               	leal	0x1(%rsi), %edx
               	addl	%edx, %ecx
               	movl	%ecx, (%rax)
               	retq

<trace_size>:
               	movl	$0x1, %eax
               	retq

<scale>:
               	leal	(%rdi,%rdi,2), %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
