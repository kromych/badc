
pointer_local_ignores_type_alignment.x64:	file format elf64-x86-64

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

<via_struct_pointer>:
               	movl	(%rdi), %eax
               	movl	0x4(%rdi), %ecx
               	addl	%ecx, %eax
               	retq

<via_scalar_pointer>:
               	movl	(%rdi), %eax
               	movl	0xc(%rdi), %ecx
               	addl	%ecx, %eax
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
