
kernel_model_extern_data.x64:	file format elf64-x86-64

Disassembly of section .text:

<read_ticks>:
               	movq	(%rip), %rax            # <addr>
		R_X86_64_PC32	ticks-0x4
               	retq

<ticks_addr>:
               	movq	$0x0, %rax
		R_X86_64_32S	ticks
               	retq

<net_index>:
               	movl	(%rip), %eax            # <addr>
		R_X86_64_PC32	net0-0x4
               	retq

<family>:
               	movzbq	(%rip), %rax            # <addr>
		R_X86_64_PC32	cpu0-0x4
               	retq

<cpu_base>:
               	movslq	%edi, %rdi
               	movq	(,%rdi,8), %rax
		R_X86_64_32S	cpu_offset
               	retq

<char_class>:
               	andq	$0xff, %rdi
               	movzbq	(,%rdi), %rax
		R_X86_64_32S	class_tab
               	retq

<cmp_fn>:
               	movq	$0x0, %rax
		R_X86_64_32S	strcmp
               	retq
