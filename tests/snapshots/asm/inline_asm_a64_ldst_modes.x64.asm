
inline_asm_a64_ldst_modes.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rcx # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %rdx # <addr>
               	leal	(%rcx,%rax), %esi
               	addl	%eax, %esi
               	addl	%ecx, %esi
               	subl	%edx, %eax
               	addl	%esi, %eax
               	addl	%edx, %eax
               	addl	%ecx, %eax
               	retq
