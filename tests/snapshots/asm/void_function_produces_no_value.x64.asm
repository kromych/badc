
void_function_produces_no_value.x64:	file format elf64-x86-64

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

<no_value_void>:
               	retq

<early_return_void>:
               	testl	%edi, %edi
               	jge	<addr>
               	retq
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
